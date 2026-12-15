use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::activity;
use crate::auth::CurrentUser;
use crate::deliveries::{self, Delivery, CHANNELS};
use crate::error::ApiError;
use crate::mailer;
use crate::notifications;
use crate::state::AppState;

const DEFAULT_PER_PAGE: i64 = 25;
const MAX_PER_PAGE: i64 = 100;

#[derive(Deserialize)]
pub struct ListQuery {
    channel: Option<String>,
    failed: Option<bool>,
    q: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct DeliveryRow {
    id: i64,
    channel: String,
    kind: String,
    title: String,
    target: String,
    ok: bool,
    error: Option<String>,
    retry_of: Option<i64>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct DeliveryList {
    deliveries: Vec<DeliveryRow>,
    total: i64,
    page: i64,
    per_page: i64,
    keep_days: i32,
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<DeliveryList>, ApiError> {
    user.require("system.deliveries")?;
    let channel = query
        .channel
        .filter(|channel| CHANNELS.contains(&channel.as_str()));
    let failed = query.failed.unwrap_or(false);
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
    let filter = r#"
        ($1::text IS NULL OR channel = $1) AND (NOT $2 OR NOT ok)
        AND ($3::text IS NULL OR title ILIKE $3 OR target ILIKE $3 OR kind ILIKE $3 OR error ILIKE $3)
    "#;
    let (total,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM deliveries WHERE {filter}"
    )))
    .bind(&channel)
    .bind(failed)
    .bind(&search)
    .fetch_one(&state.db)
    .await?;
    let rows: Vec<DeliveryRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, channel, kind, title, target, ok, error, retry_of, created_at FROM deliveries \
         WHERE {filter} ORDER BY id DESC LIMIT $4 OFFSET $5"
    )))
    .bind(&channel)
    .bind(failed)
    .bind(&search)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(DeliveryList {
        deliveries: rows,
        total,
        page,
        per_page,
        keep_days: crate::site_settings::delivery_days(&state.db).await,
    }))
}

#[derive(Serialize)]
pub struct DeliveryDetail {
    #[serde(flatten)]
    row: DeliveryRow,
    /// What was sent: the JSON for Discord, Slack and the webhook, or the
    /// email's subject, text and HTML.
    payload: Value,
}

pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<DeliveryDetail>, ApiError> {
    user.require("system.deliveries")?;
    let (row, payload) = find(&state, id).await?;
    Ok(Json(DeliveryDetail { row, payload }))
}

async fn find(state: &AppState, id: i64) -> Result<(DeliveryRow, Value), ApiError> {
    let row: Option<DeliveryRow> = sqlx::query_as(
        "SELECT id, channel, kind, title, target, ok, error, retry_of, created_at FROM deliveries WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let row = row.ok_or(ApiError::NotFound)?;
    let (payload,): (Value,) = sqlx::query_as("SELECT payload FROM deliveries WHERE id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    Ok((row, payload))
}

/// Sends the same message again, to the channel as it is set up now. The
/// result is a new line in the log.
pub async fn retry(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("system.deliveries_retry")?;
    let (row, payload) = find(&state, id).await?;
    let settings = notifications::load(&state.db).await?;
    let result: anyhow::Result<()> = match row.channel.as_str() {
        "discord" => match settings.discord_webhook_url.as_deref() {
            Some(url) => notifications::send_discord(url, &payload).await,
            None => Err(anyhow::anyhow!("There is no Discord webhook any more")),
        },
        "slack" => match settings.slack_webhook_url.as_deref() {
            Some(url) => notifications::send_slack(url, &payload).await,
            None => Err(anyhow::anyhow!("There is no Slack webhook any more")),
        },
        "webhook" => match settings.webhook_url.as_deref() {
            Some(url) => {
                notifications::send_webhook(url, settings.webhook_secret.as_deref(), &payload).await
            }
            None => Err(anyhow::anyhow!("There is no webhook any more")),
        },
        "email" => match serde_json::from_value::<mailer::Email>(payload.clone()) {
            Ok(email) => {
                if mailer::config().is_none() {
                    Err(anyhow::anyhow!("Email is not set up"))
                } else {
                    mailer::send(email).await
                }
            }
            Err(e) => Err(anyhow::anyhow!("This email can't be read: {e}")),
        },
        kind => match notifications::push_kind(kind) {
            Some(kind) => match settings.push.iter().find(|channel| channel.kind == kind) {
                Some(channel) => {
                    match serde_json::from_value::<notifications::PushMessage>(payload.clone()) {
                        Ok(message) => notifications::send_push(channel, &message).await,
                        Err(e) => Err(anyhow::anyhow!("This message can't be read: {e}")),
                    }
                }
                None => Err(anyhow::anyhow!(
                    "{} is not set up or turned off",
                    notifications::kind_name(kind)
                )),
            },
            None => Err(anyhow::anyhow!("Unknown channel")),
        },
    };
    let target = match row.channel.as_str() {
        "webhook" => settings
            .webhook_url
            .as_deref()
            .map(deliveries::host_of)
            .unwrap_or(row.target.clone()),
        kind => settings
            .push
            .iter()
            .find(|channel| channel.kind == kind)
            .map(|channel| channel.target())
            .unwrap_or(row.target.clone()),
    };
    let channel: &'static str = CHANNELS
        .iter()
        .copied()
        .find(|known| *known == row.channel)
        .unwrap_or("webhook");
    deliveries::record(
        &state.db,
        Delivery {
            channel,
            kind: &row.kind,
            title: &row.title,
            target,
            payload,
        },
        &result,
        Some(row.id),
    )
    .await;
    activity::record(
        &state.db,
        &user,
        "system",
        "sent a message again",
        None,
        &row.title,
        Some(json!({ "channel": row.channel, "ok": result.is_ok() })),
    )
    .await;
    result.map_err(|e| ApiError::BadRequest(format!("Sending again failed: {e:#}")))?;
    Ok(StatusCode::NO_CONTENT)
}
