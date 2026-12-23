//! The push URL of heartbeat checks and alert webhooks. A cron job or service
//! calls it to say it is alive, and AeroStatus marks the check down when the
//! calls stop. An alert webhook gets alerts from Grafana, Alertmanager or
//! Zabbix instead, and is down while one fires.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

fn text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|key| value.pointer(key).and_then(Value::as_str))
        .map(str::trim)
        .find(|text| !text.is_empty())
        .map(str::to_string)
}

/// Reads an alert: whether it fires and what it says. Alertmanager and
/// Grafana send `status` "firing" or "resolved" with a list of `alerts`.
/// Anything else, like a Zabbix webhook, sends its own `status` and `message`.
pub fn read_alert(body: &Value) -> Option<(bool, Option<String>)> {
    if let Some(alerts) = body.get("alerts").and_then(Value::as_array) {
        let firing: Vec<&Value> = alerts
            .iter()
            .filter(|alert| alert.get("status").and_then(Value::as_str) == Some("firing"))
            .collect();
        let fires = !firing.is_empty()
            || (alerts.is_empty() && body.get("status").and_then(Value::as_str) == Some("firing"));
        let mut message = text(
            body,
            &[
                "/commonAnnotations/summary",
                "/commonAnnotations/description",
                "/title",
                "/message",
            ],
        );
        if message.is_none() {
            message = firing.first().and_then(|alert| {
                text(
                    alert,
                    &[
                        "/annotations/summary",
                        "/annotations/description",
                        "/labels/alertname",
                    ],
                )
            });
        }
        if fires && firing.len() > 1 {
            message = message.map(|text| format!("{text} ({} alerts firing)", firing.len()));
        }
        return Some((fires, message));
    }
    let status = text(body, &["/status", "/state"])?.to_lowercase();
    let fires = match status.as_str() {
        "down" | "firing" | "alerting" | "problem" | "critical" | "error" | "1" => true,
        "up" | "resolved" | "ok" | "normal" | "0" => false,
        _ => return None,
    };
    Some((
        fires,
        text(body, &["/message", "/msg", "/subject", "/title"]),
    ))
}

pub async fn receive(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Query(query): Query<PushQuery>,
    body: Bytes,
) -> Result<Json<PushReply>, ApiError> {
    if token.len() < 16 || token.len() > 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::NotFound);
    }
    let found: Option<(String, bool, String)> = sqlx::query_as(
        "SELECT id, paused_at IS NOT NULL, check_type FROM services WHERE push_token = $1 AND check_type IN ('push', 'alert')",
    )
    .bind(&token)
    .fetch_optional(&state.db)
    .await?;
    let Some((id, paused, check_type)) = found else {
        return Err(ApiError::NotFound);
    };
    if check_type == "alert" {
        return receive_alert(&state, &id, paused, &query, &body).await;
    }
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
        server: None,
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

async fn receive_alert(
    state: &AppState,
    id: &str,
    paused: bool,
    query: &PushQuery,
    body: &[u8],
) -> Result<Json<PushReply>, ApiError> {
    if paused {
        return Ok(Json(PushReply {
            ok: true,
            message: "The check is paused, so this alert was not recorded.",
        }));
    }
    let alert = match serde_json::from_slice::<Value>(body) {
        Ok(value) => read_alert(&value),
        Err(_) => query.status.as_deref().and_then(|status| {
            read_alert(&serde_json::json!({ "status": status, "message": query.msg }))
        }),
    };
    let Some((fires, message)) = alert else {
        return Err(ApiError::BadRequest(
            "Send an alert from Grafana, Alertmanager or Zabbix, or JSON with a status like down or up.".into(),
        ));
    };
    sqlx::query("UPDATE services SET last_push_at = now() WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    let error = fires.then(|| {
        message
            .map(|text| text.chars().take(500).collect::<String>())
            .unwrap_or_else(|| "An alert is firing.".to_string())
    });
    let result = CheckResult {
        service_id: id.to_string(),
        status: if fires { "offline" } else { "online" }.to_string(),
        response_time_ms: 0,
        status_code: None,
        error,
        details: None,
        server: None,
    };
    crate::db::record(&state.db, &result)
        .await
        .map_err(ApiError::Internal)?;
    crate::notifications::after_check(&state.db, id).await;
    Ok(Json(PushReply {
        ok: true,
        message: if fires {
            "Alert recorded, the service is down."
        } else {
            "Alert resolved, the service is up."
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::read_alert;
    use serde_json::json;

    #[test]
    fn reads_alertmanager_and_grafana() {
        let firing = json!({
            "status": "firing",
            "alerts": [{ "status": "firing", "labels": { "alertname": "HighCPU" }, "annotations": {} }],
            "commonAnnotations": { "summary": "CPU above 90%" },
        });
        assert_eq!(
            read_alert(&firing),
            Some((true, Some("CPU above 90%".into())))
        );
        let resolved = json!({
            "status": "resolved",
            "alerts": [{ "status": "resolved", "labels": { "alertname": "HighCPU" } }],
        });
        assert_eq!(read_alert(&resolved).map(|(fires, _)| fires), Some(false));
        let named = json!({ "status": "firing", "alerts": [{ "status": "firing", "labels": { "alertname": "DiskFull" } }] });
        assert_eq!(read_alert(&named), Some((true, Some("DiskFull".into()))));
    }

    #[test]
    fn reads_plain_status() {
        assert_eq!(
            read_alert(&json!({ "status": "PROBLEM", "message": "Disk full" })),
            Some((true, Some("Disk full".into())))
        );
        assert_eq!(
            read_alert(&json!({ "status": "RESOLVED" })),
            Some((false, None))
        );
        assert_eq!(read_alert(&json!({ "status": "maybe" })), None);
        assert_eq!(read_alert(&json!({})), None);
    }
}
