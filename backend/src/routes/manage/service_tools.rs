use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use deadpool_redis::redis::AsyncCommands;
use serde::{Deserialize, Serialize};

use super::services::{check_group, new_push_token, remove, save_order, set_paused, unique_id};
use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::state::AppState;

const MAX_BULK: usize = 500;
const MAX_NAME_CHARS: usize = 100;

/// Columns a copy takes over as they are. The push token, check state and
/// certificate date start fresh.
const COPY_COLUMNS: &str = "check_type, url, group_id, expected_status, keyword, keyword_absent, \
    dns_record_type, dns_expected, cert_warn_days, check_interval_seconds, docker_host_id, \
    slow_above_ms, http_method, http_headers, http_body, auth_type, auth_username, auth_secret, \
    ignore_tls, timeout_seconds, max_redirects, upside_down, down_after_checks, \
    retry_interval_seconds, json_path, json_expected, http_proxy, client_cert, client_key, use_tls, probe_query, \
    cpu_limit, memory_limit, disk_limit, temperature_limit, extra_exporters, public_figures, \
    notify_channels, resend_minutes, description, public_link, show_on_page";

#[derive(Serialize)]
pub struct Created {
    id: String,
}

fn copy_name(name: &str) -> String {
    let suffix = " (copy)";
    let room = MAX_NAME_CHARS - suffix.chars().count();
    let base: String = name.chars().take(room).collect();
    format!("{}{suffix}", base.trim_end())
}

pub async fn clone(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    user.require("services.create")?;
    let original: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT name, group_id FROM services WHERE id = $1")
            .bind(&id)
            .fetch_optional(&state.db)
            .await?;
    let (name, group_id) = original.ok_or(ApiError::NotFound)?;
    let name = copy_name(&name);
    let new_id = unique_id(&state.db, "services", &name, "service").await?;

    let query = format!(
        r#"
        INSERT INTO services (id, name, {COPY_COLUMNS}, push_token, push_started_at, sort_order)
        SELECT $1, $2, {COPY_COLUMNS},
            CASE WHEN check_type IN ('push', 'alert') THEN $3 END,
            CASE WHEN check_type = 'push' THEN now() END,
            (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM services WHERE group_id IS NOT DISTINCT FROM $5)
        FROM services WHERE id = $4
        "#
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(&new_id)
        .bind(&name)
        .bind(new_push_token())
        .bind(&id)
        .bind(&group_id)
        .execute(&state.db)
        .await?;
    crate::services::scheduler::wake();

    let details = activity::created(activity::snapshot(&state.db, "services", &new_id).await);
    activity::record(
        &state.db,
        &user,
        "services",
        "copied service",
        Some(new_id.clone()),
        &name,
        details,
    )
    .await;
    Ok((StatusCode::CREATED, Json(Created { id: new_id })))
}

/// Removes every check, day and slow period of a service. Incidents and
/// maintenance stay.
pub async fn clear_history(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    user.require("services.delete")?;
    let name: Option<String> = sqlx::query_scalar("SELECT name FROM services WHERE id = $1")
        .bind(&id)
        .fetch_optional(&state.db)
        .await?;
    let name = name.ok_or(ApiError::NotFound)?;

    let mut tx = state.db.begin().await?;
    let checks = sqlx::query("DELETE FROM metrics WHERE service_id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query("DELETE FROM daily_uptime WHERE service_id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM slow_periods WHERE service_id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    for table in ["server_state", "server_metrics", "server_warnings"] {
        let query = format!("DELETE FROM {table} WHERE service_id = $1");
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE services SET slow_since = NULL, slow_ms = NULL, slow_limit_ms = NULL, next_check_at = now() WHERE id = $1",
    )
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    forget_cache(&state, &id).await;
    crate::services::scheduler::wake();

    activity::record(
        &state.db,
        &user,
        "services",
        "cleared check history",
        Some(id),
        &name,
        Some(serde_json::json!({ "checks_removed": checks })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn forget_cache(state: &AppState, id: &str) {
    if let Err(e) = crate::db::delete_daily_statuses(&state.redis, id).await {
        tracing::warn!("Could not clear the cached days of {id}: {e}");
    }
    if let Ok(mut conn) = state.redis.get().await {
        let mut keys = Vec::new();
        for range in ["day", "week", "month"] {
            keys.push(format!("response-times:{range}:{id}"));
            keys.push(format!("response-times:{range}:all"));
        }
        let _: Result<(), _> = conn.del(keys).await;
    }
}

#[derive(Deserialize)]
pub struct OrderBody {
    group_id: Option<String>,
    ids: Vec<String>,
}

/// Puts the given services in this order inside a group. Services that come
/// from another group move into it.
pub async fn order(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<OrderBody>,
) -> Result<StatusCode, ApiError> {
    user.require("services.edit")?;
    if body.ids.len() > 2_000 {
        return Err(ApiError::BadRequest("Too many services.".into()));
    }
    check_group(&state.db, &body.group_id).await?;
    let moved: Vec<(String, String)> = sqlx::query_as(
        r#"
        UPDATE services SET group_id = $1
        WHERE id = ANY($2) AND group_id IS DISTINCT FROM $1
        RETURNING id, name
        "#,
    )
    .bind(&body.group_id)
    .bind(&body.ids)
    .fetch_all(&state.db)
    .await?;
    save_order(&state.db, "services", body.ids).await?;
    let group = group_name(&state, &body.group_id).await;
    for (id, name) in moved {
        activity::record(
            &state.db,
            &user,
            "services",
            "moved service",
            Some(id),
            &name,
            Some(serde_json::json!({ "group": group })),
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn group_name(state: &AppState, group_id: &Option<String>) -> String {
    let Some(id) = group_id else {
        return "Other".into();
    };
    sqlx::query_scalar("SELECT name FROM groups WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| id.clone())
}

#[derive(Deserialize)]
pub struct GroupOrderBody {
    ids: Vec<String>,
}

pub async fn group_order(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<GroupOrderBody>,
) -> Result<StatusCode, ApiError> {
    user.require("groups.edit")?;
    if body.ids.len() > 2_000 {
        return Err(ApiError::BadRequest("Too many groups.".into()));
    }
    save_order(&state.db, "groups", body.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct BulkBody {
    ids: Vec<String>,
    action: String,
    #[serde(default)]
    group_id: Option<String>,
}

#[derive(Serialize)]
pub struct BulkResult {
    done: usize,
}

pub async fn bulk(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<BulkBody>,
) -> Result<Json<BulkResult>, ApiError> {
    if body.ids.is_empty() {
        return Err(ApiError::BadRequest("Pick at least one service.".into()));
    }
    if body.ids.len() > MAX_BULK {
        return Err(ApiError::BadRequest(format!(
            "Pick at most {MAX_BULK} services at once."
        )));
    }
    let mut ids = body.ids.clone();
    ids.sort();
    ids.dedup();
    let done = match body.action.as_str() {
        "delete" => {
            user.require("services.delete")?;
            let mut done = 0;
            for id in &ids {
                match remove(&state, &user, id).await {
                    Ok(()) => done += 1,
                    Err(ApiError::NotFound) => {}
                    Err(e) => return Err(e),
                }
            }
            done
        }
        "pause" | "resume" => {
            user.require("services.edit")?;
            let paused = body.action == "pause";
            let mut done = 0;
            for id in &ids {
                match set_paused(&state, &user, id, paused).await {
                    Ok(()) => done += 1,
                    Err(ApiError::NotFound) => {}
                    Err(e) => return Err(e),
                }
            }
            done
        }
        "move" => {
            user.require("services.edit")?;
            check_group(&state.db, &body.group_id).await?;
            let moved: Vec<(String, String)> = sqlx::query_as(
                r#"
                WITH picked AS (
                    SELECT id, ROW_NUMBER() OVER (ORDER BY sort_order, name) AS position
                    FROM services WHERE id = ANY($2) AND group_id IS DISTINCT FROM $1
                )
                UPDATE services s
                SET group_id = $1,
                    sort_order = (SELECT COALESCE(MAX(sort_order), -1) FROM services WHERE group_id IS NOT DISTINCT FROM $1) + p.position
                FROM picked p WHERE s.id = p.id
                RETURNING s.id, s.name
                "#,
            )
            .bind(&body.group_id)
            .bind(&ids)
            .fetch_all(&state.db)
            .await?;
            let group = group_name(&state, &body.group_id).await;
            for (id, name) in &moved {
                activity::record(
                    &state.db,
                    &user,
                    "services",
                    "moved service",
                    Some(id.clone()),
                    name,
                    Some(serde_json::json!({ "group": group })),
                )
                .await;
            }
            moved.len()
        }
        _ => return Err(ApiError::BadRequest("Unknown action.".into())),
    };
    Ok(Json(BulkResult { done }))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Uptimes {
    uptime_day: Option<f64>,
    uptime_month: Option<f64>,
    uptime_year: Option<f64>,
    avg_ms_day: Option<f64>,
    checks_day: i64,
    first_check: Option<DateTime<Utc>>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Event {
    kind: String,
    at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
    title: Option<String>,
    link_id: Option<i64>,
}

#[derive(Serialize)]
pub struct Overview {
    uptime: Uptimes,
    events: Vec<Event>,
}

/// Numbers and recent events for the detail page of a service.
pub async fn overview(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<Json<Overview>, ApiError> {
    user.require("services.view")?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM services WHERE id = $1)")
        .bind(&id)
        .fetch_one(&state.db)
        .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }

    // The checks are kept for a limited time, so the year comes from the
    // daily rollups, plus today from the checks.
    let uptime: Uptimes = sqlx::query_as(
        r#"
        SELECT
            (SELECT AVG((status = 'online')::int)::float8 * 100 FROM metrics
                WHERE service_id = $1 AND checked_at > now() - interval '1 day') AS uptime_day,
            (SELECT AVG((status = 'online')::int)::float8 * 100 FROM metrics
                WHERE service_id = $1 AND checked_at > now() - interval '30 days') AS uptime_month,
            (SELECT 100 - SUM(downtime_minutes)::float8 * 100 / (COUNT(*) * 1440) FROM daily_uptime
                WHERE service_id = $1 AND day > current_date - 365 AND status <> 'no_data') AS uptime_year,
            (SELECT AVG(response_time)::float8 FROM metrics
                WHERE service_id = $1 AND status = 'online' AND checked_at > now() - interval '1 day') AS avg_ms_day,
            (SELECT COUNT(*) FROM metrics
                WHERE service_id = $1 AND checked_at > now() - interval '1 day') AS checks_day,
            LEAST(
                (SELECT MIN(checked_at) FROM metrics WHERE service_id = $1),
                (SELECT MIN(day)::timestamptz FROM daily_uptime WHERE service_id = $1 AND status <> 'no_data')
            ) AS first_check
        "#,
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await?;
    let uptime = Uptimes {
        uptime_year: uptime.uptime_year.or(uptime.uptime_month),
        ..uptime
    };

    let events: Vec<Event> = sqlx::query_as(
        r#"
        SELECT * FROM (
            SELECT CASE WHEN status = 'online' THEN 'up' ELSE 'down' END AS kind,
                   checked_at AS at, NULL::timestamptz AS ended_at, error AS title, NULL::bigint AS link_id
            FROM (
                SELECT status, checked_at, error,
                       LAG(status) OVER (ORDER BY checked_at) AS previous
                FROM metrics
                WHERE service_id = $1 AND checked_at > now() - interval '90 days'
            ) checks
            WHERE previous IS NOT NULL AND previous <> status
            UNION ALL
            SELECT 'slow', started_at, ended_at, NULL, NULL
            FROM slow_periods
            WHERE service_id = $1 AND started_at > now() - interval '90 days'
            UNION ALL
            SELECT 'limit', started_at, ended_at, message, NULL
            FROM server_warnings
            WHERE service_id = $1 AND started_at > now() - interval '90 days'
            UNION ALL
            SELECT 'incident', created_at, resolved_at, title, id
            FROM incidents
            WHERE $1 = ANY(affected_services) AND created_at > now() - interval '365 days'
            UNION ALL
            SELECT 'maintenance', scheduled_start, scheduled_end, title, id
            FROM maintenance
            WHERE $1 = ANY(affected_services) AND status <> 'cancelled'
              AND scheduled_start > now() - interval '365 days' AND scheduled_start < now()
        ) events
        ORDER BY at DESC
        LIMIT 30
        "#,
    )
    .bind(&id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(Overview { uptime, events }))
}

#[derive(Deserialize)]
pub struct RangeQuery {
    range: Option<String>,
}

#[derive(Serialize)]
pub struct ResponseTimes {
    range: String,
    bucket_seconds: i64,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    points: Vec<Point>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Point {
    t: DateTime<Utc>,
    ms: i32,
}

/// The response-time graph of one service in the panel, also when it is
/// hidden from the status page. A year comes from the daily rollups.
pub async fn response_times(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<ResponseTimes>, ApiError> {
    user.require("services.view")?;
    let range = query.range.unwrap_or_default();
    Ok(Json(times_for(&state, &[id], range).await?))
}

#[derive(Deserialize)]
pub struct ManyQuery {
    ids: Option<String>,
    range: Option<String>,
}

/// `ids` is a comma separated list of service ids. The points average all of them.
pub async fn many_response_times(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<ManyQuery>,
) -> Result<Json<ResponseTimes>, ApiError> {
    user.require("services.view")?;
    let ids: Vec<String> = query
        .ids
        .unwrap_or_default()
        .split(',')
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    if ids.len() > 500 {
        return Err(ApiError::BadRequest("Too many services.".into()));
    }
    let range = query.range.unwrap_or_default();
    Ok(Json(times_for(&state, &ids, range).await?))
}

async fn times_for(
    state: &AppState,
    ids: &[String],
    range: String,
) -> Result<ResponseTimes, ApiError> {
    let to = Utc::now();
    if range == "year" {
        let from = to - Duration::days(365);
        let days: Vec<(NaiveDate, i32)> = sqlx::query_as(
            "SELECT day, ROUND(AVG(avg_response_ms))::int FROM daily_uptime WHERE service_id = ANY($1) AND day > current_date - 365 AND avg_response_ms IS NOT NULL GROUP BY day ORDER BY day",
        )
        .bind(ids)
        .fetch_all(&state.db)
        .await?;
        let points = days
            .into_iter()
            .filter_map(|(day, ms)| {
                day.and_hms_opt(0, 0, 0).map(|start| Point {
                    t: start.and_utc(),
                    ms,
                })
            })
            .collect();
        return Ok(ResponseTimes {
            range,
            bucket_seconds: 86_400,
            from,
            to,
            points,
        });
    }
    let (range, span, bucket) = match range.as_str() {
        "week" => ("week", Duration::days(7), 30 * 60),
        "month" => ("month", Duration::days(30), 2 * 60 * 60),
        _ => ("day", Duration::hours(24), 5 * 60),
    };
    let from = to - span;
    let points: Vec<Point> = sqlx::query_as(
        r#"
        SELECT to_timestamp(floor(extract(epoch FROM checked_at) / $3) * $3) AS t,
               ROUND(AVG(response_time))::int AS ms
        FROM metrics
        WHERE service_id = ANY($1) AND checked_at >= $2 AND status = 'online'
        GROUP BY 1
        ORDER BY 1
        "#,
    )
    .bind(ids)
    .bind(from)
    .bind(bucket as f64)
    .fetch_all(&state.db)
    .await?;
    Ok(ResponseTimes {
        range: range.to_string(),
        bucket_seconds: bucket,
        from,
        to,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::copy_name;

    #[test]
    fn copy_name_stays_within_the_limit() {
        assert_eq!(copy_name("API"), "API (copy)");
        let long = "x".repeat(120);
        let copied = copy_name(&long);
        assert_eq!(copied.chars().count(), 100);
        assert!(copied.ends_with(" (copy)"));
    }
}
