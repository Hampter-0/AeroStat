//! The Subscribers page: who gets updates by email, and the switch that lets
//! visitors subscribe.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::mailer;
use crate::site_settings;
use crate::state::AppState;
use crate::status_pages::Scope;
use crate::subscribers;

const DEFAULT_PER_PAGE: i64 = 25;
const MAX_PER_PAGE: i64 = 100;

#[derive(Deserialize)]
pub struct ListQuery {
    q: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Serialize)]
pub struct SubscriberRow {
    id: i64,
    email: String,
    /// The picked parts of the page, or None for everything.
    groups: Option<Vec<String>>,
    /// The name of the extra status page, or None for the main one.
    page: Option<String>,
    confirmed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct StoredRow {
    id: i64,
    email: String,
    group_ids: Option<Vec<String>>,
    page_id: Option<i64>,
    confirmed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct SubscriberList {
    enabled: bool,
    /// The kinds of updates subscribers get.
    events: Vec<String>,
    /// Mail is set up, so confirm links and updates can be sent.
    mail_ready: bool,
    /// The status page address is set, so the links in emails work.
    url_ready: bool,
    subscribers: Vec<SubscriberRow>,
    /// There are extra status pages, so the list says which one each is for.
    has_pages: bool,
    total: i64,
    confirmed: i64,
    page: i64,
    per_page: i64,
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<SubscriberList>, ApiError> {
    user.require("subscribers.view")?;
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
    let (total, confirmed): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(confirmed_at) FROM subscribers WHERE $1::text IS NULL OR email ILIKE $1",
    )
    .bind(&search)
    .fetch_one(&state.db)
    .await?;
    let rows: Vec<StoredRow> = sqlx::query_as(
        "SELECT id, email, group_ids, page_id, confirmed_at, created_at FROM subscribers \
             WHERE $1::text IS NULL OR email ILIKE $1 ORDER BY id DESC LIMIT $2 OFFSET $3",
    )
    .bind(&search)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&state.db)
    .await?;
    let scopes = Scope::all(&state.db).await?;
    let mut choices = std::collections::HashMap::new();
    for scope in &scopes {
        choices.insert(
            scope.page_id(),
            subscribers::choices(&state.db, scope).await?,
        );
    }
    let page_name = |id: Option<i64>| {
        let page = scopes
            .iter()
            .find_map(|scope| scope.page().filter(|page| Some(page.id) == id));
        page.map(|page| page.name.clone())
    };
    Ok(Json(SubscriberList {
        enabled: subscribers::turned_on(&state.db, &Scope::Main).await,
        events: subscribers::events(&state.db).await,
        mail_ready: mailer::config().is_some(),
        url_ready: site_settings::public_url(&state.db).await.is_some(),
        subscribers: rows
            .into_iter()
            .map(|row| SubscriberRow {
                id: row.id,
                email: row.email,
                groups: subscribers::labels(
                    &row.group_ids,
                    choices.get(&row.page_id).map(Vec::as_slice).unwrap_or(&[]),
                ),
                page: page_name(row.page_id),
                confirmed_at: row.confirmed_at,
                created_at: row.created_at,
            })
            .collect(),
        has_pages: scopes.len() > 1,
        total,
        confirmed,
        page,
        per_page,
    }))
}

#[derive(Deserialize)]
pub struct SettingsBody {
    enabled: bool,
}

pub async fn save_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<SettingsBody>,
) -> Result<StatusCode, ApiError> {
    user.require("subscribers.edit")?;
    let before = subscribers::turned_on(&state.db, &Scope::Main).await;
    let value = if body.enabled { "true" } else { "" };
    site_settings::store(&state.db, site_settings::SUBSCRIBE_EMAIL, value).await?;
    if before != body.enabled {
        let action = if body.enabled {
            "turned on updates by email"
        } else {
            "turned off updates by email"
        };
        activity::record(&state.db, &user, "subscribers", action, None, "", None).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct EventsBody {
    events: Vec<String>,
}

pub async fn save_events(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<EventsBody>,
) -> Result<StatusCode, ApiError> {
    user.require("subscribers.edit")?;
    let before = subscribers::events(&state.db).await;
    let value = subscribers::events_value(&body.events);
    site_settings::store(&state.db, site_settings::SUBSCRIBE_EVENTS, &value).await?;
    let after = subscribers::events(&state.db).await;
    if before != after {
        activity::record(
            &state.db,
            &user,
            "subscribers",
            "changed which updates subscribers get",
            None,
            "",
            Some(json!({ "before": before, "after": after })),
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("subscribers.delete")?;
    let email: Option<String> =
        sqlx::query_scalar("DELETE FROM subscribers WHERE id = $1 RETURNING email")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let email = email.ok_or(ApiError::NotFound)?;
    activity::record(
        &state.db,
        &user,
        "subscribers",
        "removed subscriber",
        Some(id.to_string()),
        &email,
        Some(json!({ "email": email })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
