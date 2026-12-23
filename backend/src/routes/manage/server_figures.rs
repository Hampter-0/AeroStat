//! The figures and graphs of a server check, only in the panel.

use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::services::exporters::Figures;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct RangeQuery {
    range: Option<String>,
}

#[derive(Serialize)]
pub struct ServerFigures {
    range: &'static str,
    bucket_seconds: i32,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    /// None until the first check that worked.
    figures: Option<Figures>,
    read_at: Option<DateTime<Utc>>,
    warnings: Vec<Warning>,
    series: Vec<Series>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Warning {
    message: String,
    started_at: DateTime<Utc>,
}

/// One line in a graph, like the disk "/".
#[derive(Serialize)]
pub struct Series {
    metric: String,
    target: String,
    points: Vec<Point>,
}

#[derive(Serialize)]
pub struct Point {
    t: DateTime<Utc>,
    value: f64,
    highest: f64,
}

#[derive(sqlx::FromRow)]
struct Last {
    figures: Option<sqlx::types::Json<Figures>>,
    read_at: Option<DateTime<Utc>>,
}

type Row = (String, String, DateTime<Utc>, f64, f64);

pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<ServerFigures>, ApiError> {
    user.require("services.view")?;
    let last: Option<Last> = sqlx::query_as(
        "SELECT st.figures, st.read_at FROM services s LEFT JOIN server_state st ON st.service_id = s.id WHERE s.id = $1",
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await?;
    let last = last.ok_or(ApiError::NotFound)?;

    // Which stored figures to use, and how many seconds one point covers.
    let (range, days, minutes, bucket) = match query.range.as_deref() {
        Some("week") => ("week", 7, 5_i16, 30 * 60),
        Some("month") => ("month", 30, 60, 2 * 60 * 60),
        Some("year") => ("year", 365, 60, 24 * 60 * 60),
        _ => ("day", 1, 5, 5 * 60),
    };
    let to = Utc::now();
    let from = to - Duration::days(days);
    let rows: Vec<Row> = sqlx::query_as(
        r#"
        SELECT metric, target,
               to_timestamp(floor(extract(epoch FROM bucket) / $4) * $4) AS t,
               SUM(total) / SUM(samples) AS value,
               MAX(highest) AS highest
        FROM server_metrics
        WHERE service_id = $1 AND minutes = $2 AND bucket >= $3
        GROUP BY metric, target, t
        ORDER BY metric, target, t
        "#,
    )
    .bind(&id)
    .bind(minutes)
    .bind(from)
    .bind(bucket)
    .fetch_all(&state.db)
    .await?;
    let warnings: Vec<Warning> = sqlx::query_as(
        "SELECT message, started_at FROM server_warnings WHERE service_id = $1 AND ended_at IS NULL ORDER BY started_at",
    )
    .bind(&id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(ServerFigures {
        range,
        bucket_seconds: bucket,
        from,
        to,
        figures: last.figures.map(|figures| figures.0),
        read_at: last.read_at,
        warnings,
        series: into_series(rows),
    }))
}

/// `rows` are sorted by metric and target.
fn into_series(rows: Vec<Row>) -> Vec<Series> {
    let mut series: Vec<Series> = Vec::new();
    for (metric, target, t, value, highest) in rows {
        let point = Point { t, value, highest };
        match series.last_mut() {
            Some(last) if last.metric == metric && last.target == target => last.points.push(point),
            _ => series.push(Series {
                metric,
                target,
                points: vec![point],
            }),
        }
    }
    series
}
