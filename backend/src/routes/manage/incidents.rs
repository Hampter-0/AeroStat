use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::models::{Incident, StatusUpdate};
use crate::notifications::{self, Event};
use crate::state::AppState;

const PERMISSION: &str = "incidents";
const STATUSES: [&str; 4] = ["investigating", "identified", "monitoring", "resolved"];
const SEVERITIES: [&str; 3] = ["minor", "major", "critical"];

#[derive(Deserialize)]
pub struct CreateIncident {
    title: String,
    description: Option<String>,
    severity: String,
    affected_services: Vec<String>,
    status: String,
    message: String,
    /// When it started, for an incident that is posted late. Defaults to now.
    started_at: Option<DateTime<Utc>>,
    /// When it was fixed. Given, it makes a past incident that is resolved
    /// straight away. With status "resolved" and no time, it is now.
    resolved_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct UpdateIncident {
    title: String,
    description: Option<String>,
    severity: String,
    affected_services: Vec<String>,
    started_at: Option<DateTime<Utc>>,
    /// Only for a resolved incident: moves its Resolved update.
    resolved_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct UpdateBody {
    status: String,
    message: String,
    /// Shows the update at another time than when it was posted.
    created_at: Option<DateTime<Utc>>,
}

/// A minute of slack so a browser clock that runs a little ahead still works.
fn check_not_future(time: DateTime<Utc>, what: &str) -> Result<(), ApiError> {
    if time > Utc::now() + Duration::minutes(1) {
        return Err(ApiError::BadRequest(format!(
            "{what} can't be in the future"
        )));
    }
    Ok(())
}

async fn first_update_at(db: &PgPool, id: i64) -> Result<Option<DateTime<Utc>>, ApiError> {
    let first: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT MIN(created_at) FROM incident_updates WHERE incident_id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    Ok(first)
}

fn clean_title(title: &str) -> Result<String, ApiError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "Title must be 1-200 characters".into(),
        ));
    }
    Ok(title.to_string())
}

fn clean_message(message: &str) -> Result<String, ApiError> {
    let message = message.trim();
    if message.is_empty() {
        return Err(ApiError::BadRequest("Message can't be empty".into()));
    }
    Ok(message.to_string())
}

fn clean_description(description: Option<String>) -> Option<String> {
    description
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn check_status(status: &str) -> Result<(), ApiError> {
    if STATUSES.contains(&status) {
        return Ok(());
    }
    Err(ApiError::BadRequest(format!("Unknown status: {status}")))
}

fn check_severity(severity: &str) -> Result<(), ApiError> {
    if SEVERITIES.contains(&severity) {
        return Ok(());
    }
    Err(ApiError::BadRequest(format!(
        "Unknown severity: {severity}"
    )))
}

async fn check_services(db: &PgPool, ids: &[String]) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Err(ApiError::BadRequest(
            "Pick at least one affected service".into(),
        ));
    }
    let (known,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM services WHERE id = ANY($1)")
        .bind(ids)
        .fetch_one(db)
        .await?;
    if known as usize != ids.len() {
        return Err(ApiError::BadRequest(
            "One or more services don't exist".into(),
        ));
    }
    Ok(())
}

async fn log(
    state: &AppState,
    user: &CurrentUser,
    action: &str,
    id: Option<i64>,
    title: &str,
    details: Option<Value>,
) {
    activity::record(
        &state.db,
        user,
        PERMISSION,
        action,
        id.map(|id| id.to_string()),
        title,
        details,
    )
    .await;
}

async fn snapshot(state: &AppState, table: &str, id: i64) -> Option<Value> {
    activity::snapshot(&state.db, table, &id.to_string()).await
}

async fn find_incident(db: &PgPool, id: i64) -> Result<Incident, ApiError> {
    let incident: Option<Incident> = sqlx::query_as("SELECT * FROM incidents WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?;
    incident.ok_or(ApiError::NotFound)
}

/// The incident's status always mirrors its newest update; resolved_at is the
/// time of that update when it is "resolved".
async fn sync_status(db: &PgPool, id: i64) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        UPDATE incidents i
        SET status = latest.status,
            resolved_at = CASE WHEN latest.status = 'resolved' THEN latest.created_at ELSE NULL END
        FROM (
            SELECT status, created_at FROM incident_updates
            WHERE incident_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT 1
        ) latest
        WHERE i.id = $1
        "#,
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<CreateIncident>,
) -> Result<(StatusCode, Json<Incident>), ApiError> {
    user.require("incidents.create")?;
    let title = clean_title(&body.title)?;
    let message = clean_message(&body.message)?;
    let mut status = body.status.clone();
    if body.resolved_at.is_some() {
        status = "resolved".to_string();
    }
    check_status(&status)?;
    check_severity(&body.severity)?;
    check_services(&state.db, &body.affected_services).await?;

    let now = Utc::now();
    let started_at = body.started_at.unwrap_or(now);
    check_not_future(started_at, "The start time")?;
    // A resolved incident is a backfill of something that already happened.
    // Its one update is posted at the time it was fixed, so the incident runs
    // from started_at to resolved_at. Like Statuspage, nobody is notified.
    let backfill = status == "resolved";
    let mut update_at = started_at;
    if backfill {
        let resolved_at = body.resolved_at.unwrap_or(now);
        check_not_future(resolved_at, "The resolve time")?;
        if resolved_at < started_at {
            return Err(ApiError::BadRequest(
                "It can't be resolved before it started".into(),
            ));
        }
        update_at = resolved_at;
    }

    let mut tx = state.db.begin().await?;
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO incidents (title, description, status, severity, affected_services, created_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(&title)
    .bind(clean_description(body.description))
    .bind(&status)
    .bind(&body.severity)
    .bind(&body.affected_services)
    .bind(started_at)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO incident_updates (incident_id, status, message, created_at) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(&status)
        .bind(&message)
        .bind(update_at)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    sync_status(&state.db, id).await?;
    let details = activity::created(snapshot(&state, "incidents", id).await);
    let mut action = "created incident";
    if backfill {
        action = "added a past incident";
    }
    log(&state, &user, action, Some(id), &title, details).await;
    if backfill {
        return Ok((
            StatusCode::CREATED,
            Json(find_incident(&state.db, id).await?),
        ));
    }
    notifications::notify(
        &state.db,
        Event::IncidentCreated {
            id,
            title: title.clone(),
            status: status.clone(),
            severity: body.severity.clone(),
            message: message.clone(),
            services: body.affected_services.clone(),
        },
    );
    Ok((
        StatusCode::CREATED,
        Json(find_incident(&state.db, id).await?),
    ))
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<UpdateIncident>,
) -> Result<Json<Incident>, ApiError> {
    user.require("incidents.edit")?;
    let incident = find_incident(&state.db, id).await?;
    let before = snapshot(&state, "incidents", id).await;
    let title = clean_title(&body.title)?;
    check_severity(&body.severity)?;
    check_services(&state.db, &body.affected_services).await?;

    let started_at = body.started_at.unwrap_or(incident.created_at);
    if started_at != incident.created_at {
        check_not_future(started_at, "The start time")?;
        if let Some(first) = first_update_at(&state.db, id).await? {
            if started_at > first {
                return Err(ApiError::BadRequest(
                    "It can't start after its first update. Move that update first".into(),
                ));
            }
        }
    }

    // The end of a resolved incident is the time of its newest update, the
    // Resolved one. Moving the end moves that update; it has to stay after
    // every other update, or another one would become the newest.
    let mut moved_end: Option<(i64, DateTime<Utc>)> = None;
    if let Some(resolved_at) = body.resolved_at {
        if incident.status != "resolved" {
            return Err(ApiError::BadRequest(
                "It is still going on. Post a Resolved update to end it".into(),
            ));
        }
        if Some(resolved_at) != incident.resolved_at {
            check_not_future(resolved_at, "The end time")?;
            if resolved_at < started_at {
                return Err(ApiError::BadRequest(
                    "It can't end before it started".into(),
                ));
            }
            let (last_id, previous): (i64, Option<DateTime<Utc>>) = sqlx::query_as(
                r#"
                SELECT latest.id,
                    (SELECT MAX(created_at) FROM incident_updates WHERE incident_id = $1 AND id <> latest.id)
                FROM (
                    SELECT id FROM incident_updates WHERE incident_id = $1
                    ORDER BY created_at DESC, id DESC LIMIT 1
                ) latest
                "#,
            )
            .bind(id)
            .fetch_one(&state.db)
            .await?;
            if let Some(previous) = previous {
                if resolved_at < previous {
                    return Err(ApiError::BadRequest(
                        "It can't end before its other updates. Move those first".into(),
                    ));
                }
            }
            moved_end = Some((last_id, resolved_at));
        }
    }

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        UPDATE incidents SET title = $1, description = $2, severity = $3, affected_services = $4, created_at = $5
        WHERE id = $6
        "#,
    )
    .bind(&title)
    .bind(clean_description(body.description))
    .bind(&body.severity)
    .bind(&body.affected_services)
    .bind(started_at)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if let Some((update_id, resolved_at)) = moved_end {
        sqlx::query("UPDATE incident_updates SET created_at = $1 WHERE id = $2")
            .bind(resolved_at)
            .bind(update_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    sync_status(&state.db, id).await?;

    let details = activity::changes(before, snapshot(&state, "incidents", id).await);
    log(&state, &user, "edited incident", Some(id), &title, details).await;
    Ok(Json(find_incident(&state.db, id).await?))
}

pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("incidents.delete")?;
    let incident = find_incident(&state.db, id).await?;
    let before = snapshot(&state, "incidents", id).await;
    sqlx::query("DELETE FROM incidents WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    log(
        &state,
        &user,
        "deleted incident",
        None,
        &incident.title,
        activity::deleted(before),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<UpdateBody>,
) -> Result<(StatusCode, Json<StatusUpdate>), ApiError> {
    user.require("incidents.update")?;
    let incident = find_incident(&state.db, id).await?;
    check_status(&body.status)?;
    let message = clean_message(&body.message)?;

    // An update can be dated back, for something you post afterwards. One that
    // is more than a few minutes old is news to nobody, so it isn't sent out.
    let now = Utc::now();
    let posted_at = body.created_at.unwrap_or(now);
    check_not_future(posted_at, "An update")?;
    if posted_at < incident.created_at {
        return Err(ApiError::BadRequest(
            "An update can't be before the incident started. Change the start time first".into(),
        ));
    }
    let backdated = posted_at < now - Duration::minutes(5);

    let created: StatusUpdate = sqlx::query_as(
        r#"
        INSERT INTO incident_updates (incident_id, status, message, created_at)
        VALUES ($1, $2, $3, $4)
        RETURNING id, status, message, created_at
        "#,
    )
    .bind(id)
    .bind(&body.status)
    .bind(&message)
    .bind(posted_at)
    .fetch_one(&state.db)
    .await?;

    sync_status(&state.db, id).await?;
    let action = if body.status == "resolved" {
        "resolved incident"
    } else {
        "posted an update on incident"
    };
    let details = Some(json!({ "update": created }));
    log(&state, &user, action, Some(id), &incident.title, details).await;
    if backdated {
        return Ok((StatusCode::CREATED, Json(created)));
    }
    notifications::notify(
        &state.db,
        Event::IncidentUpdated {
            id,
            title: incident.title.clone(),
            status: body.status.clone(),
            severity: incident.severity.clone(),
            message: message.clone(),
            services: incident.affected_services.clone().unwrap_or_default(),
        },
    );
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn edit_update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, update_id)): Path<(i64, i64)>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<StatusUpdate>, ApiError> {
    user.require("incidents.edit")?;
    check_status(&body.status)?;
    let message = clean_message(&body.message)?;
    let incident = find_incident(&state.db, id).await?;
    if let Some(time) = body.created_at {
        check_not_future(time, "An update")?;
        if time < incident.created_at {
            return Err(ApiError::BadRequest(
                "An update can't be before the incident started. Change the start time first"
                    .into(),
            ));
        }
    }
    let before = snapshot(&state, "incident_updates", update_id).await;

    let edited: Option<StatusUpdate> = sqlx::query_as(
        r#"
        UPDATE incident_updates SET status = $1, message = $2, created_at = COALESCE($3, created_at)
        WHERE id = $4 AND incident_id = $5
        RETURNING id, status, message, created_at
        "#,
    )
    .bind(&body.status)
    .bind(&message)
    .bind(body.created_at)
    .bind(update_id)
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let edited = edited.ok_or(ApiError::NotFound)?;

    sync_status(&state.db, id).await?;
    let incident = find_incident(&state.db, id).await?;
    let details = activity::changes(
        before,
        snapshot(&state, "incident_updates", update_id).await,
    );
    log(
        &state,
        &user,
        "edited an update on incident",
        Some(id),
        &incident.title,
        details,
    )
    .await;
    Ok(Json(edited))
}

pub async fn delete_update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, update_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    user.require("incidents.edit")?;

    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM incident_updates WHERE incident_id = $1")
            .bind(id)
            .fetch_one(&state.db)
            .await?;
    if count <= 1 {
        return Err(ApiError::BadRequest(
            "An incident needs at least one update. Delete the incident instead".into(),
        ));
    }

    let before = snapshot(&state, "incident_updates", update_id).await;
    let deleted = sqlx::query("DELETE FROM incident_updates WHERE id = $1 AND incident_id = $2")
        .bind(update_id)
        .bind(id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    sync_status(&state.db, id).await?;
    let incident = find_incident(&state.db, id).await?;
    log(
        &state,
        &user,
        "deleted an update on incident",
        Some(id),
        &incident.title,
        activity::deleted(before),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, serde::Serialize)]
pub struct Meeting {
    url: Option<String>,
}

/// The call link of an incident, for the team only.
pub async fn meeting(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Meeting>, ApiError> {
    user.require("incidents.view")?;
    let url: Option<Option<String>> =
        sqlx::query_scalar("SELECT meeting_url FROM incidents WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let url = url.ok_or(ApiError::NotFound)?;
    Ok(Json(Meeting { url }))
}

/// Sets or clears the call link. Only http and https links.
pub async fn set_meeting(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<Meeting>,
) -> Result<StatusCode, ApiError> {
    user.require("incidents.edit")?;
    let incident = find_incident(&state.db, id).await?;
    let url = body
        .url
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty());
    if let Some(url) = &url {
        let parsed = reqwest::Url::parse(url).map_err(|_| {
            ApiError::BadRequest("Enter a full link, like https://meet.jit.si/our-call".into())
        })?;
        if !matches!(parsed.scheme(), "http" | "https") || url.len() > 2000 {
            return Err(ApiError::BadRequest(
                "The link must start with https:// or http://".into(),
            ));
        }
    }
    sqlx::query("UPDATE incidents SET meeting_url = $2 WHERE id = $1")
        .bind(id)
        .bind(&url)
        .execute(&state.db)
        .await?;
    let action = if url.is_some() {
        "set the call link of incident"
    } else {
        "removed the call link of incident"
    };
    log(&state, &user, action, Some(id), &incident.title, None).await;
    Ok(StatusCode::NO_CONTENT)
}
