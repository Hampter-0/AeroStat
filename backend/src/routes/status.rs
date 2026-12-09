use axum::{extract::State, Json};

use crate::state::AppState;

/// Public, so it never includes the check URL: that can be an internal address.
#[derive(serde::Serialize, sqlx::FromRow)]
pub struct ServiceStatus {
    id: String,
    name: String,
    group_id: Option<String>,
    group_name: Option<String>,
    /// Empty while paused, so the last check before pausing doesn't count.
    status: Option<String>,
    paused: bool,
    response_time_ms: Option<i32>,
    checked_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The last check is much older than the interval, so the checker may be
    /// stuck and the status out of date.
    stale: bool,
    /// Set while the service answers slower than its limit.
    slow_ms: Option<i32>,
    slow_limit_ms: Option<i32>,
}

pub async fn get(State(state): State<AppState>) -> Json<Vec<ServiceStatus>> {
    let rows: Vec<ServiceStatus> = sqlx::query_as(
        r#"
        SELECT
            s.id,
            s.name,
            s.group_id,
            g.name AS group_name,
            CASE WHEN s.paused_at IS NULL THEN m.status END AS status,
            s.paused_at IS NOT NULL AS paused,
            m.response_time AS response_time_ms,
            m.checked_at,
            (s.paused_at IS NULL AND m.checked_at < now() - make_interval(secs => s.check_interval_seconds * 3 + 120)) IS TRUE AS stale,
            s.slow_ms,
            s.slow_limit_ms
        FROM services s
        LEFT JOIN groups g ON g.id = s.group_id
        LEFT JOIN LATERAL (
            SELECT status, response_time, checked_at
            FROM metrics
            WHERE metrics.service_id = s.id
            ORDER BY checked_at DESC
            LIMIT 1
        ) m ON true
        ORDER BY g.sort_order, s.sort_order
        "#,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    Json(rows)
}
