//! The push URL of heartbeat checks. A cron job or service calls it to say it
//! is alive, and AeroStat marks the check down when the calls stop.

use axum::extract::{Path, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::models::CheckResult;
use crate::state::AppState;

/// Calls closer together than this count once, so a loop can't fill the
/// check history.
const MIN_SECONDS_BETWEEN: i32 = 5;

#[derive(Deserialize)]
pub struct PushQuery {
    /// "down" reports a problem, anything else counts as up.
    status: Option<String>,
    /// Why it is down, shown in the check history.
    msg: Option<String>,
    /// A response time in milliseconds to show on the status page.
    ping: Option<f64>,
}

#[derive(Serialize)]
pub struct PushReply {
    ok: bool,
    message: &'static str,
}

pub async fn receive(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Query(query): Query<PushQuery>,
) -> Result<Json<PushReply>, ApiError> {
    if token.len() < 16 || token.len() > 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::NotFound);
    }
    let found: Option<(String, bool)> = sqlx::query_as(
        "SELECT id, paused_at IS NOT NULL FROM services WHERE push_token = $1 AND check_type = 'push'",
    )
    .bind(&token)
    .fetch_optional(&state.db)
    .await?;
    let Some((id, paused)) = found else {
        return Err(ApiError::NotFound);
    };
    if paused {
        return Ok(Json(PushReply {
            ok: true,
            message: "The check is paused, so this heartbeat was not recorded.",
        }));
    }

    // The next deadline moves with every heartbeat, with the same slack as
    // the scheduler uses.
    let claimed: Option<String> = sqlx::query_scalar(
        r#"
        UPDATE services
        SET last_push_at = now(),
            next_check_at = now() + make_interval(secs => check_interval_seconds + GREATEST(10, check_interval_seconds / 10))
        WHERE id = $1 AND (last_push_at IS NULL OR last_push_at < now() - make_interval(secs => $2))
        RETURNING id
        "#,
    )
    .bind(&id)
    .bind(MIN_SECONDS_BETWEEN)
    .fetch_optional(&state.db)
    .await?;
    if claimed.is_none() {
        return Ok(Json(PushReply {
            ok: true,
            message: "Received. Heartbeats less than 5 seconds apart count once.",
        }));
    }

    let down = query.status.as_deref().map(str::trim) == Some("down");
    let mut error = None;
    if down {
        let reason = query
            .msg
            .map(|text| text.trim().chars().take(500).collect::<String>())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "The service reported that it is down.".to_string());
        error = Some(reason);
    }
    let response_time_ms = query
        .ping
        .filter(|ms| ms.is_finite())
        .map(|ms| ms.clamp(0.0, 600_000.0).round() as i32)
        .unwrap_or(0);
    let result = CheckResult {
        service_id: id.clone(),
        status: if down { "offline" } else { "online" }.to_string(),
        response_time_ms,
        status_code: None,
        error,
        details: None,
    };
    crate::db::record(&state.db, &result)
        .await
        .map_err(ApiError::Internal)?;
    crate::notifications::after_check(&state.db, &id).await;
    Ok(Json(PushReply {
        ok: true,
        message: "Heartbeat recorded.",
    }))
}
