use axum::{extract::Path, extract::State, Json};
use serde::Serialize;

use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::models::{attach_latest, latest_updates, Maintenance, StatusUpdate, WithLatest};
use crate::state::AppState;
use crate::status_pages::Scope;

/// Status follows the schedule; only "cancelled" is set by hand.
const SELECT_MAINTENANCE: &str = r#"
    SELECT
        id,
        title,
        description,
        CASE
            WHEN status = 'cancelled' THEN 'cancelled'
            WHEN now() < scheduled_start THEN 'scheduled'
            WHEN now() < scheduled_end THEN 'in_progress'
            ELSE 'completed'
        END AS status,
        affected_services,
        scheduled_start,
        scheduled_end,
        created_at,
        repeat_kind,
        repeat_cron,
        repeat_timezone
    FROM maintenance
"#;

#[derive(Serialize)]
pub struct MaintenanceDetail {
    #[serde(flatten)]
    maintenance: Maintenance,
    updates: Vec<StatusUpdate>,
}

pub async fn list(
    State(state): State<AppState>,
    scope: Scope,
) -> Result<Json<Vec<WithLatest<Maintenance>>>, ApiError> {
    Ok(Json(load_list(&state, &scope).await?))
}

/// All maintenance, also on other status pages, for the panel.
pub async fn list_all(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<WithLatest<Maintenance>>>, ApiError> {
    user.require("maintenance.view")?;
    Ok(Json(load_list(&state, &Scope::Everything).await?))
}

async fn load_list(
    state: &AppState,
    scope: &Scope,
) -> Result<Vec<WithLatest<Maintenance>>, ApiError> {
    let query = format!(
        "{SELECT_MAINTENANCE} WHERE {} ORDER BY scheduled_start DESC",
        scope.event_sql("maintenance")
    );
    let mut rows: Vec<Maintenance> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .fetch_all(&state.db)
        .await?;
    for row in &mut rows {
        if let Some(services) = &row.affected_services {
            row.affected_services = Some(scope.keep(&state.db, services).await?);
        }
    }

    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let latest = latest_updates(&state.db, "maintenance_updates", "maintenance_id", &ids).await;
    Ok(attach_latest(rows, |row| row.id, latest))
}

pub async fn get(
    State(state): State<AppState>,
    scope: Scope,
    Path(id): Path<i64>,
) -> Result<Json<MaintenanceDetail>, ApiError> {
    Ok(Json(load_one(&state, &scope, id).await?))
}

/// One maintenance window with all its services, for the panel.
pub async fn get_any(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<MaintenanceDetail>, ApiError> {
    user.require("maintenance.view")?;
    Ok(Json(load_one(&state, &Scope::Everything, id).await?))
}

async fn load_one(state: &AppState, scope: &Scope, id: i64) -> Result<MaintenanceDetail, ApiError> {
    let query = format!(
        "{SELECT_MAINTENANCE} WHERE id = $1 AND {}",
        scope.event_sql("maintenance")
    );
    let mut maintenance: Maintenance = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    if let Some(services) = &maintenance.affected_services {
        maintenance.affected_services = Some(scope.keep(&state.db, services).await?);
    }

    let updates: Vec<StatusUpdate> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"
        SELECT u.id, u.status, u.message, u.created_at,
            COALESCE((
                SELECT array_agg(s.name ORDER BY g.sort_order NULLS LAST, s.sort_order)
                FROM services s
                LEFT JOIN groups g ON g.id = s.group_id
                WHERE s.id = ANY(u.affected_services) AND {}
            ), '{{}}') AS services
        FROM maintenance_updates u
        WHERE u.maintenance_id = $1
        ORDER BY u.created_at DESC
        "#,
        scope.service_sql()
    )))
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    Ok(MaintenanceDetail {
        maintenance,
        updates,
    })
}

#[derive(sqlx::FromRow)]
struct CalendarRow {
    id: i64,
    title: String,
    description: Option<String>,
    status: String,
    scheduled_start: chrono::DateTime<chrono::Utc>,
    scheduled_end: chrono::DateTime<chrono::Utc>,
    created_at: chrono::DateTime<chrono::Utc>,
    services: Vec<String>,
}

/// Text in an iCalendar value: backslashes, commas, semicolons and line
/// breaks are escaped.
fn ical_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Lines longer than 75 bytes go on the next line after a space, without
/// cutting a character in half.
fn ical_fold(line: &str, out: &mut String) {
    let mut used = 0;
    for ch in line.chars() {
        let size = ch.len_utf8();
        if used + size > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used += size;
    }
    out.push_str("\r\n");
}

fn ical_time(time: chrono::DateTime<chrono::Utc>) -> String {
    time.format("%Y%m%dT%H%M%SZ").to_string()
}

/// The maintenance calendar for the team: past 90 days and everything ahead.
/// Services hidden from the status page are left out unless the calendar
/// settings say otherwise. Only works with the secret address from the
/// Calendar integration, anything else is a 404.
pub async fn calendar(
    State(state): State<AppState>,
    axum::extract::Path(token): axum::extract::Path<String>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use sha2::{Digest, Sha256};

    let token = token.trim_end_matches(".ics");
    let stored = crate::site_settings::calendar_token(&state.db).await;
    let matches = stored.is_some_and(|stored| {
        crate::subscribers::valid_token(token)
            && Sha256::digest(stored.as_bytes()) == Sha256::digest(token.as_bytes())
    });
    if !matches {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    calendar_file(&state).await
}

async fn calendar_file(state: &AppState) -> axum::response::Response {
    use axum::response::IntoResponse;

    let hidden = crate::site_settings::calendar_hidden(&state.db).await;
    let rows: Vec<CalendarRow> = sqlx::query_as(
        r#"
        SELECT m.id, m.title, m.description, m.status, m.scheduled_start, m.scheduled_end, m.created_at,
            COALESCE((
                SELECT array_agg(s.name ORDER BY g.sort_order NULLS LAST, s.sort_order)
                FROM services s
                LEFT JOIN groups g ON g.id = s.group_id
                WHERE s.id = ANY(m.affected_services)
                    AND ($1 OR (s.show_on_page AND (g.id IS NULL OR g.show_on_page)))
            ), '{}') AS services
        FROM maintenance m
        WHERE m.scheduled_end > now() - interval '90 days'
            AND ($1 OR (COALESCE(cardinality(m.affected_services), 0) = 0 AND NOT m.off_main_page) OR EXISTS (
                SELECT 1 FROM services s
                LEFT JOIN groups g ON g.id = s.group_id
                WHERE s.id = ANY(m.affected_services)
                    AND s.show_on_page AND (g.id IS NULL OR g.show_on_page)
            ))
        ORDER BY m.scheduled_start
        "#,
    )
    .bind(hidden)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let site = crate::notifications::site_name(&state.db).await;
    let base = crate::site_settings::public_url(&state.db).await;
    let host = base
        .as_deref()
        .and_then(|url| reqwest::Url::parse(url).ok())
        .and_then(|url| url.host_str().map(str::to_string))
        // Part of each event's id. Another name would add every event twice.
        .unwrap_or_else(|| "aerostat.local".into());

    let mut out = String::new();
    for line in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//AeroStatus//Maintenance//EN",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
        "REFRESH-INTERVAL;VALUE=DURATION:PT1H",
        "X-PUBLISHED-TTL:PT1H",
    ] {
        ical_fold(line, &mut out);
    }
    ical_fold(
        &format!("X-WR-CALNAME:{}", ical_text(&format!("{site} maintenance"))),
        &mut out,
    );
    let now = ical_time(chrono::Utc::now());
    for row in rows {
        let mut details = Vec::new();
        if let Some(description) = row.description.as_deref() {
            details.push(description.to_string());
        }
        if !row.services.is_empty() {
            details.push(format!("Affected services: {}", row.services.join(", ")));
        }
        let mut link = None;
        if let Some(base) = &base {
            let url = format!("{}/maintenance/{}", base.trim_end_matches('/'), row.id);
            details.push(url.clone());
            link = Some(url);
        }
        ical_fold("BEGIN:VEVENT", &mut out);
        ical_fold(&format!("UID:maintenance-{}@{}", row.id, host), &mut out);
        ical_fold(&format!("DTSTAMP:{now}"), &mut out);
        ical_fold(&format!("CREATED:{}", ical_time(row.created_at)), &mut out);
        ical_fold(
            &format!("DTSTART:{}", ical_time(row.scheduled_start)),
            &mut out,
        );
        ical_fold(&format!("DTEND:{}", ical_time(row.scheduled_end)), &mut out);
        ical_fold(&format!("SUMMARY:{}", ical_text(&row.title)), &mut out);
        if !details.is_empty() {
            ical_fold(
                &format!("DESCRIPTION:{}", ical_text(&details.join("\n\n"))),
                &mut out,
            );
        }
        if let Some(link) = link {
            ical_fold(&format!("URL:{link}"), &mut out);
        }
        if row.status == "cancelled" {
            ical_fold("STATUS:CANCELLED", &mut out);
        } else {
            ical_fold("STATUS:CONFIRMED", &mut out);
        }
        ical_fold("TRANSP:TRANSPARENT", &mut out);
        ical_fold("END:VEVENT", &mut out);
    }
    ical_fold("END:VCALENDAR", &mut out);
    (
        [
            (
                axum::http::header::CONTENT_TYPE,
                "text/calendar; charset=utf-8",
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                "inline; filename=\"maintenance.ics\"",
            ),
            (axum::http::header::CACHE_CONTROL, "no-store"),
        ],
        out,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_long_lines_on_characters() {
        let mut out = String::new();
        ical_fold(&format!("SUMMARY:{}", "é".repeat(60)), &mut out);
        for line in out.split("\r\n") {
            assert!(line.len() <= 75);
        }
        assert!(out.starts_with("SUMMARY:é"));
    }

    #[test]
    fn escapes_text() {
        assert_eq!(ical_text("a, b; c\nd\\"), "a\\, b\\; c\\nd\\\\");
    }
}
