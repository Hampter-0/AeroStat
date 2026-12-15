//! The check log: every check of every service, newest first, with filters.

use axum::extract::{Query, State};
use axum::Json;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::site_settings;
use crate::state::AppState;

const DEFAULT_PER_PAGE: i64 = 25;
const MAX_PER_PAGE: i64 = 100;

/// Counting stops here, so a long history doesn't make every page slow.
const COUNT_LIMIT: i64 = 10_000;

#[derive(Deserialize)]
pub struct CheckQuery {
    page: Option<i64>,
    per_page: Option<i64>,
    service: Option<String>,
    /// "up" or "down".
    status: Option<String>,
    /// Days in the site's timezone, both included.
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    q: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct CheckEntry {
    id: i64,
    service_id: String,
    service_name: String,
    status: String,
    response_time: i32,
    status_code: Option<i32>,
    error: Option<String>,
    details: Option<String>,
    checked_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ServiceOption {
    id: String,
    name: String,
}

#[derive(Serialize)]
pub struct CheckLog {
    entries: Vec<CheckEntry>,
    total: i64,
    /// There are more than `total` matches, it stopped counting.
    more: bool,
    page: i64,
    per_page: i64,
    services: Vec<ServiceOption>,
    keep_days: i32,
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<CheckQuery>,
) -> Result<Json<CheckLog>, ApiError> {
    user.require("services.view")?;
    let tz = site_settings::timezone(&state.db).await;
    let from: Option<DateTime<Utc>> = query.from.map(|day| site_settings::day_bounds(day, tz).0);
    let to: Option<DateTime<Utc>> = query.to.map(|day| site_settings::day_bounds(day, tz).1);
    let failed: Option<bool> = match query.status.as_deref() {
        Some("up") => Some(false),
        Some("down") => Some(true),
        _ => None,
    };
    let service = query.service.filter(|id| !id.is_empty());
    let search = query
        .q
        .map(|q| q.trim().chars().take(100).collect::<String>())
        .filter(|q| !q.is_empty())
        .map(|q| super::activity::like_pattern(&q));
    let per_page = query
        .per_page
        .unwrap_or(DEFAULT_PER_PAGE)
        .clamp(1, MAX_PER_PAGE);
    let page = query.page.unwrap_or(1).max(1);

    let filter = r#"
        ($1::text IS NULL OR m.service_id = $1)
        AND ($2::boolean IS NULL OR ($2 AND m.status <> 'online') OR (NOT $2 AND m.status = 'online'))
        AND ($3::timestamptz IS NULL OR m.checked_at >= $3)
        AND ($4::timestamptz IS NULL OR m.checked_at < $4)
        AND ($5::text IS NULL OR s.name ILIKE $5 OR m.error ILIKE $5
            OR m.status_code::text ILIKE $5)
    "#;

    let (counted,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM (SELECT 1 FROM metrics m JOIN services s ON s.id = m.service_id WHERE {filter} LIMIT {}) found",
        COUNT_LIMIT + 1
    )))
    .bind(&service)
    .bind(failed)
    .bind(from)
    .bind(to)
    .bind(&search)
    .fetch_one(&state.db)
    .await?;

    let entries: Vec<CheckEntry> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"
        SELECT m.id, m.service_id, s.name AS service_name, m.status, m.response_time,
            m.status_code, m.error, m.details, m.checked_at
        FROM metrics m JOIN services s ON s.id = m.service_id
        WHERE {filter}
        ORDER BY m.checked_at DESC, m.id DESC
        LIMIT $6 OFFSET $7
        "#
    )))
    .bind(&service)
    .bind(failed)
    .bind(from)
    .bind(to)
    .bind(&search)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&state.db)
    .await?;

    let services: Vec<ServiceOption> = sqlx::query_as(
        "SELECT s.id, s.name FROM services s LEFT JOIN groups g ON g.id = s.group_id ORDER BY g.sort_order NULLS LAST, s.sort_order, s.name",
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(CheckLog {
        entries,
        total: counted.min(COUNT_LIMIT),
        more: counted > COUNT_LIMIT,
        page,
        per_page,
        services,
        keep_days: site_settings::retention_days(&state.db, state.default_retention_days).await,
    }))
}
