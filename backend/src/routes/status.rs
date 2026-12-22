use axum::{extract::State, Json};

use crate::state::AppState;
use crate::status_pages::Scope;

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
    description: Option<String>,
    /// Where the name links to, set in the panel.
    link: Option<String>,
    /// Whether the group starts open on the status page.
    group_open: Option<bool>,
    /// True when the service or its group is hidden from the main status page.
    /// Only for the panel.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
}

pub async fn get(State(state): State<AppState>, scope: Scope) -> Json<Vec<ServiceStatus>> {
    Json(load(&state.db, &scope).await)
}

/// Every service, also those hidden from the status page, for the panel.
pub async fn get_all(
    State(state): State<AppState>,
    user: crate::auth::CurrentUser,
) -> Result<Json<Vec<ServiceStatus>>, crate::error::ApiError> {
    user.require("services.view")?;
    Ok(Json(load(&state.db, &Scope::Everything).await))
}

async fn load(db: &sqlx::PgPool, scope: &Scope) -> Vec<ServiceStatus> {
    let panel = matches!(scope, Scope::Everything);
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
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
            s.slow_limit_ms,
            s.description,
            s.public_link AS link,
            g.open_by_default AS group_open,
            $1 AND NOT (s.show_on_page AND (g.id IS NULL OR g.show_on_page)) AS hidden
        FROM services s
        LEFT JOIN groups g ON g.id = s.group_id
        LEFT JOIN LATERAL (
            SELECT status, response_time, checked_at
            FROM metrics
            WHERE metrics.service_id = s.id
            ORDER BY checked_at DESC
            LIMIT 1
        ) m ON true
        WHERE {}
        ORDER BY g.sort_order, s.sort_order
        "#,
        scope.service_sql()
    )))
    .bind(panel)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}
