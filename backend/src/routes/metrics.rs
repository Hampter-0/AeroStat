//! /metrics in the Prometheus text format, for Prometheus and Grafana. Needs
//! an API key from System → API keys.

use std::fmt::Write;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(sqlx::FromRow)]
struct ServiceRow {
    id: String,
    name: String,
    check_type: String,
    group_name: Option<String>,
    paused: bool,
    slow: bool,
    cert_expires_at: Option<DateTime<Utc>>,
    status: Option<String>,
    response_time: Option<i32>,
    checked_at: Option<DateTime<Utc>>,
    uptime_day: Option<f64>,
    uptime_week: Option<f64>,
}

/// Escapes a label value: backslash, double quote and new line.
fn label(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn metric(out: &mut String, name: &str, kind: &str, help: &str) {
    let _ = writeln!(out, "# HELP {name} {help}");
    let _ = writeln!(out, "# TYPE {name} {kind}");
}

pub async fn get(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    if !crate::api_keys::check(&state.db, &headers).await {
        return Ok((
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            "Send an API key from System → API keys as: Authorization: Bearer <key>\n",
        )
            .into_response());
    }
    let services: Vec<ServiceRow> = sqlx::query_as(
        r#"
        SELECT s.id, s.name, s.check_type, g.name AS group_name,
               s.paused_at IS NOT NULL AS paused, s.slow_since IS NOT NULL AS slow,
               s.cert_expires_at, m.status, m.response_time, m.checked_at,
               day.ratio AS uptime_day, week.ratio AS uptime_week
        FROM services s
        LEFT JOIN groups g ON g.id = s.group_id
        LEFT JOIN LATERAL (
            SELECT status, response_time, checked_at FROM metrics
            WHERE service_id = s.id ORDER BY checked_at DESC LIMIT 1
        ) m ON true
        LEFT JOIN LATERAL (
            SELECT AVG((status = 'online')::int)::float8 AS ratio FROM metrics
            WHERE service_id = s.id AND checked_at > now() - interval '1 day'
        ) day ON true
        LEFT JOIN LATERAL (
            SELECT AVG((status = 'online')::int)::float8 AS ratio FROM metrics
            WHERE service_id = s.id AND checked_at > now() - interval '7 days'
        ) week ON true
        ORDER BY g.sort_order NULLS LAST, s.sort_order, s.name
        "#,
    )
    .fetch_all(&state.db)
    .await?;
    let (open_incidents,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM incidents WHERE status <> 'resolved'")
            .fetch_one(&state.db)
            .await?;
    let (maintenance,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM maintenance WHERE status = 'in_progress'")
            .fetch_one(&state.db)
            .await?;

    let mut out = String::new();
    metric(
        &mut out,
        "aerostat_info",
        "gauge",
        "The running AeroStat version.",
    );
    let _ = writeln!(
        out,
        "aerostat_info{{version=\"{}\"}} 1",
        env!("CARGO_PKG_VERSION")
    );

    let labels: Vec<String> = services
        .iter()
        .map(|service| {
            format!(
                "service=\"{}\",name=\"{}\",group=\"{}\",type=\"{}\"",
                label(&service.id),
                label(&service.name),
                label(service.group_name.as_deref().unwrap_or("")),
                label(&service.check_type)
            )
        })
        .collect();

    let series: [(&str, &str, &str); 8] = [
        (
            "aerostat_service_up",
            "gauge",
            "1 when the last check passed, 0 when it failed.",
        ),
        (
            "aerostat_service_paused",
            "gauge",
            "1 while the service is paused.",
        ),
        (
            "aerostat_service_slow",
            "gauge",
            "1 while the checks take longer than the service's slow limit.",
        ),
        (
            "aerostat_service_response_time_milliseconds",
            "gauge",
            "How long the last check took.",
        ),
        (
            "aerostat_service_last_check_timestamp_seconds",
            "gauge",
            "When the last check ran, as a Unix time.",
        ),
        (
            "aerostat_service_uptime_ratio_1d",
            "gauge",
            "Share of passed checks over the last day, from 0 to 1.",
        ),
        (
            "aerostat_service_uptime_ratio_7d",
            "gauge",
            "Share of passed checks over the last 7 days, from 0 to 1.",
        ),
        (
            "aerostat_service_certificate_expiry_timestamp_seconds",
            "gauge",
            "When the TLS certificate expires, as a Unix time.",
        ),
    ];
    for (index, (name, kind, help)) in series.iter().enumerate() {
        metric(&mut out, name, kind, help);
        for (service, labels) in services.iter().zip(&labels) {
            let value: Option<String> = match index {
                0 => service
                    .status
                    .as_ref()
                    .map(|status| if status == "online" { "1" } else { "0" }.to_string()),
                1 => Some(if service.paused { "1" } else { "0" }.to_string()),
                2 => Some(if service.slow { "1" } else { "0" }.to_string()),
                3 => service.response_time.map(|ms| ms.to_string()),
                4 => service.checked_at.map(|at| at.timestamp().to_string()),
                5 => service.uptime_day.map(|ratio| format!("{ratio:.5}")),
                6 => service.uptime_week.map(|ratio| format!("{ratio:.5}")),
                _ => service.cert_expires_at.map(|at| at.timestamp().to_string()),
            };
            if let Some(value) = value {
                let _ = writeln!(out, "{name}{{{labels}}} {value}");
            }
        }
    }

    metric(
        &mut out,
        "aerostat_incidents_open",
        "gauge",
        "Incidents that are not resolved.",
    );
    let _ = writeln!(out, "aerostat_incidents_open {open_incidents}");
    metric(
        &mut out,
        "aerostat_maintenance_in_progress",
        "gauge",
        "Maintenance windows going on now.",
    );
    let _ = writeln!(out, "aerostat_maintenance_in_progress {maintenance}");

    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        out,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_labels() {
        assert_eq!(label("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }
}
