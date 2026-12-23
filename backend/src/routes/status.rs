use axum::{extract::State, Json};

use crate::services::exporters::Figures;
use crate::state::AppState;
use crate::status_pages::Scope;

/// The figures of a server that can be shown to visitors.
pub const PUBLIC_FIGURES: [&str; 4] = ["cpu", "memory", "disk", "network"];

/// The chosen figures of a server, without names, sizes or anything else that
/// says what kind of server it is. A figure that was not chosen is left out,
/// and one that is not known right now is null.
#[derive(serde::Serialize, Default, Debug, PartialEq)]
pub struct ServerSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    cpu_percent: Option<Option<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    memory_percent: Option<Option<i64>>,
    /// The fullest disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    disk_percent: Option<Option<i64>>,
    /// Bytes per second.
    #[serde(skip_serializing_if = "Option::is_none")]
    received: Option<Option<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sent: Option<Option<i64>>,
}

impl ServerSummary {
    /// None when nothing was chosen.
    fn new(chosen: &[String], figures: Option<&Figures>) -> Option<ServerSummary> {
        if chosen.is_empty() {
            return None;
        }
        let whole = |value: Option<f64>| value.map(|value| value.round() as i64);
        let mut summary = ServerSummary::default();
        for figure in chosen {
            match figure.as_str() {
                "cpu" => summary.cpu_percent = Some(whole(figures.and_then(|f| f.cpu))),
                "memory" => {
                    let memory = figures.and_then(|f| f.memory.as_ref());
                    summary.memory_percent = Some(whole(memory.map(|space| space.percent)));
                }
                "disk" => {
                    let fullest = figures
                        .and_then(|f| f.disks.iter().map(|disk| disk.percent).reduce(f64::max));
                    summary.disk_percent = Some(whole(fullest));
                }
                "network" => {
                    summary.received = Some(whole(figures.and_then(|f| f.received)));
                    summary.sent = Some(whole(figures.and_then(|f| f.sent)));
                }
                _ => {}
            }
        }
        Some(summary)
    }
}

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
    #[serde(skip)]
    public_figures: Vec<String>,
    /// Only while the server is up and the last check is not too old.
    #[serde(skip)]
    figures: Option<sqlx::types::Json<Figures>>,
    /// Set for a server check that shows figures to visitors.
    #[sqlx(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    server: Option<ServerSummary>,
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
    let mut services: Vec<ServiceStatus> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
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
            s.public_figures,
            CASE WHEN s.paused_at IS NULL AND m.status = 'online'
                AND st.read_at >= now() - make_interval(secs => s.check_interval_seconds * 3 + 120)
                THEN st.figures END AS figures,
            $1 AND NOT (s.show_on_page AND (g.id IS NULL OR g.show_on_page)) AS hidden
        FROM services s
        LEFT JOIN groups g ON g.id = s.group_id
        LEFT JOIN server_state st ON st.service_id = s.id AND s.public_figures <> '{{}}'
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
    .unwrap_or_else(|e| {
        tracing::error!("The status of the services could not be loaded: {e}");
        Vec::new()
    });
    for service in &mut services {
        let figures = service.figures.as_ref().map(|figures| &figures.0);
        service.server = ServerSummary::new(&service.public_figures, figures);
    }
    services
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::exporters::Space;

    fn space(name: &str, percent: f64) -> Space {
        Space {
            name: name.into(),
            percent,
            ..Space::default()
        }
    }

    fn json(chosen: &[&str], figures: Option<&Figures>) -> serde_json::Value {
        let chosen: Vec<String> = chosen.iter().map(|name| name.to_string()).collect();
        serde_json::to_value(ServerSummary::new(&chosen, figures)).unwrap()
    }

    #[test]
    fn visitors_only_get_what_was_chosen() {
        let figures = Figures {
            host: Some("db1".into()),
            system: Some("Debian".into()),
            cpu: Some(5.6),
            memory: Some(space("memory", 39.4)),
            disks: vec![space("/", 35.0), space("/secret", 71.2)],
            received: Some(1000.4),
            sent: Some(20.0),
            ..Figures::default()
        };
        assert_eq!(json(&[], Some(&figures)), serde_json::Value::Null);
        assert_eq!(
            json(&["cpu", "disk"], Some(&figures)),
            serde_json::json!({ "cpu_percent": 6, "disk_percent": 71 })
        );
        assert_eq!(
            json(&["memory", "network"], Some(&figures)),
            serde_json::json!({ "memory_percent": 39, "received": 1000, "sent": 20 })
        );
    }

    #[test]
    fn a_figure_that_is_not_known_is_null() {
        assert_eq!(
            json(&["cpu", "memory"], None),
            serde_json::json!({ "cpu_percent": null, "memory_percent": null })
        );
    }
}
