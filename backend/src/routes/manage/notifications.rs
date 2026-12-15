use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::notifications::{self, EVENT_KINDS};
use crate::state::AppState;

const PERMISSION: &str = "settings";

#[derive(Serialize)]
pub struct NotificationView {
    /// Never the full URL: it works as a password for posting to the channel.
    discord_configured: bool,
    discord_hint: Option<String>,
    slack_configured: bool,
    slack_hint: Option<String>,
    webhook_configured: bool,
    webhook_hint: Option<String>,
    /// Never the secret itself.
    webhook_secret_set: bool,
    /// Set under Settings → General; shown so the page can say where links go.
    public_url: Option<String>,
    events: Vec<String>,
    available_events: Vec<&'static str>,
    /// Channels turned off with their switch. Their URL is kept.
    disabled_channels: Vec<String>,
    /// A mail server is set up and mail isn't turned off.
    email_configured: bool,
    /// Telegram, Teams, ntfy, Gotify, Pushover, Matrix and Signal.
    push: Vec<PushView>,
    /// The secret part of the calendar address, when the calendar is on.
    calendar_token: Option<String>,
    /// The calendar shows services hidden from the status page too.
    calendar_hidden_services: bool,
}

#[derive(Deserialize)]
pub struct NotificationBody {
    /// Missing keeps the current webhook, an empty string removes it.
    discord_webhook_url: Option<String>,
    /// Same rules as Discord: missing keeps it, empty removes it.
    slack_webhook_url: Option<String>,
    webhook_url: Option<String>,
    webhook_secret: Option<String>,
    events: Vec<String>,
}

/// Missing keeps the value, an empty string removes it.
fn change(value: Option<String>) -> Option<Option<String>> {
    match value.map(|text| text.trim().to_string()) {
        None => None,
        Some(text) if text.is_empty() => Some(None),
        Some(text) => Some(Some(text)),
    }
}

fn change_text(change: &Option<Option<String>>) -> &'static str {
    match change {
        None => "unchanged",
        Some(None) => "removed",
        Some(Some(_)) => "changed",
    }
}

fn hint(url: &str) -> String {
    let tail: String = url
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<NotificationView>, ApiError> {
    user.require("settings.notifications")?;
    let settings = notifications::load_saved(&state.db).await?;
    Ok(Json(NotificationView {
        discord_configured: settings.discord_webhook_url.is_some(),
        discord_hint: settings.discord_webhook_url.as_deref().map(hint),
        slack_configured: settings.slack_webhook_url.is_some(),
        slack_hint: settings.slack_webhook_url.as_deref().map(hint),
        webhook_configured: settings.webhook_url.is_some(),
        webhook_hint: settings
            .webhook_url
            .as_deref()
            .map(crate::deliveries::host_of),
        webhook_secret_set: settings.webhook_secret.is_some(),
        public_url: settings.public_url,
        events: settings.events,
        available_events: EVENT_KINDS.to_vec(),
        disabled_channels: settings.disabled_channels,
        email_configured: crate::mailer::config().is_some(),
        push: push_views(&settings.push),
        calendar_token: crate::site_settings::calendar_token(&state.db).await,
        calendar_hidden_services: crate::site_settings::calendar_hidden(&state.db).await,
    }))
}

#[derive(Serialize)]
pub struct CalendarView {
    token: String,
}

/// Turns the calendar on, or gives it a new address. The old address stops
/// working right away.
pub async fn new_calendar(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<CalendarView>, ApiError> {
    user.require("settings.notifications")?;
    let renewed = crate::site_settings::calendar_token(&state.db)
        .await
        .is_some();
    let token = crate::subscribers::new_token();
    crate::site_settings::store(&state.db, crate::site_settings::CALENDAR_TOKEN, &token).await?;
    let action = if renewed { "new address" } else { "turned on" };
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": "calendar", "channel_action": action })),
    )
    .await;
    Ok(Json(CalendarView { token }))
}

#[derive(Deserialize)]
pub struct CalendarOptions {
    hidden_services: bool,
}

/// Puts services hidden from the status page in the calendar, or leaves them
/// out. Maintenance on hidden services only is left out with them.
pub async fn calendar_options(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<CalendarOptions>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    let value = if body.hidden_services { "true" } else { "" };
    crate::site_settings::store(&state.db, crate::site_settings::CALENDAR_HIDDEN, value).await?;
    let action = if body.hidden_services {
        "hidden services shown"
    } else {
        "hidden services left out"
    };
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": "calendar", "channel_action": action })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Turns the calendar off. Its address stops working.
pub async fn remove_calendar(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    crate::site_settings::store(&state.db, crate::site_settings::CALENDAR_TOKEN, "").await?;
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": "calendar", "channel_action": "turned off" })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<NotificationBody>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    for kind in &body.events {
        if !EVENT_KINDS.contains(&kind.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "Unknown notification: {kind}"
            )));
        }
    }

    let webhook_change = match body.discord_webhook_url.map(|url| url.trim().to_string()) {
        None => None,
        Some(url) if url.is_empty() => Some(None),
        Some(url) => {
            if !notifications::is_discord_webhook(&url) {
                return Err(ApiError::BadRequest(
                    "Paste a Discord webhook URL, it starts with https://discord.com/api/webhooks/"
                        .into(),
                ));
            }
            Some(Some(url))
        }
    };

    let slack_change = change(body.slack_webhook_url);
    if let Some(Some(url)) = &slack_change {
        if !notifications::is_slack_webhook(url) {
            return Err(ApiError::BadRequest(
                "Paste a Slack incoming webhook URL, it starts with https://hooks.slack.com/services/"
                    .into(),
            ));
        }
    }
    let hook_change = change(body.webhook_url);
    if let Some(Some(url)) = &hook_change {
        let valid = reqwest::Url::parse(url)
            .map(|parsed| matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some())
            .unwrap_or(false);
        if !valid || url.len() > 2000 {
            return Err(ApiError::BadRequest(
                "The webhook URL must start with http:// or https://".into(),
            ));
        }
    }
    let secret_change = change(body.webhook_secret);
    if let Some(Some(secret)) = &secret_change {
        if secret.len() > 200 {
            return Err(ApiError::BadRequest(
                "The webhook secret can be at most 200 characters".into(),
            ));
        }
    }

    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE notification_settings SET events = $1, updated_at = now()")
        .bind(&body.events)
        .execute(&mut *tx)
        .await?;
    if let Some(webhook) = &webhook_change {
        sqlx::query("UPDATE notification_settings SET discord_webhook_url = $1")
            .bind(webhook)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(url) = &slack_change {
        sqlx::query("UPDATE notification_settings SET slack_webhook_url = $1")
            .bind(url)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(url) = &hook_change {
        sqlx::query("UPDATE notification_settings SET webhook_url = $1")
            .bind(url)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(secret) = &secret_change {
        sqlx::query("UPDATE notification_settings SET webhook_secret = $1")
            .bind(secret)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    let webhook_text = match &webhook_change {
        None => "unchanged",
        Some(None) => "removed",
        Some(Some(_)) => "changed",
    };
    let details = json!({
        "events": body.events,
        "discord_webhook": webhook_text,
        "slack_webhook": change_text(&slack_change),
        "webhook": change_text(&hook_change),
        "webhook_secret": change_text(&secret_change),
    });
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(details),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct TestSent {
    pub sent: Vec<&'static str>,
}

/// Sends a sample message right away to every channel that is on and by
/// email to you, so a wrong webhook shows up as an error.
pub async fn test(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<TestSent>, ApiError> {
    user.require("settings.notifications")?;
    let settings = notifications::load(&state.db).await?;
    let sent = notifications::send_test_message(&state.db, &settings, user.email.clone())
        .await
        .map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    if sent.is_empty() {
        return Err(ApiError::BadRequest(
            "Turn on a channel, or email with an address on your profile, first".into(),
        ));
    }
    Ok(Json(TestSent { sent }))
}

#[derive(Deserialize)]
pub struct ChannelEnabled {
    enabled: bool,
}

/// Turns a channel on or off without forgetting its URL.
pub async fn set_channel(
    State(state): State<AppState>,
    user: CurrentUser,
    axum::extract::Path(channel): axum::extract::Path<String>,
    Json(body): Json<ChannelEnabled>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    let Some(channel) = notifications::CHANNELS
        .iter()
        .find(|name| **name == channel)
        .copied()
    else {
        return Err(ApiError::NotFound);
    };
    let query = if body.enabled {
        "UPDATE notification_settings SET disabled_channels = array_remove(disabled_channels, $1), updated_at = now()"
    } else {
        "UPDATE notification_settings SET disabled_channels = array_append(array_remove(disabled_channels, $1), $1), updated_at = now()"
    };
    sqlx::query(query).bind(channel).execute(&state.db).await?;
    let action = if body.enabled {
        "turned on"
    } else {
        "turned off"
    };
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": channel, "channel_action": action })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct PushView {
    kind: &'static str,
    /// Every required field has a value.
    configured: bool,
    /// The plain fields, like a chat ID or a server address.
    values: serde_json::Map<String, serde_json::Value>,
    /// Which tokens are saved. Never the tokens themselves.
    secrets_set: Vec<&'static str>,
}

pub(super) fn push_views(channels: &[notifications::PushChannel]) -> Vec<PushView> {
    notifications::PUSH_KINDS
        .iter()
        .map(|kind| {
            let saved = channels.iter().find(|channel| channel.kind == *kind);
            let specs = notifications::fields(kind);
            let mut values = serde_json::Map::new();
            let mut secrets_set = Vec::new();
            if let Some(channel) = saved {
                for spec in specs {
                    match channel.get(spec.id) {
                        Some(_) if spec.secret => secrets_set.push(spec.id),
                        Some(value) => {
                            values.insert(spec.id.to_string(), json!(value));
                        }
                        None => {}
                    }
                }
            }
            PushView {
                kind,
                configured: saved.is_some_and(|channel| channel.ready()),
                values,
                secrets_set,
            }
        })
        .collect()
}

#[derive(Deserialize)]
pub struct PushBody {
    /// Plain fields are saved as sent, empty removes them. A token that is
    /// missing or empty keeps the saved one.
    values: std::collections::HashMap<String, String>,
}

fn push_kind(kind: &str) -> Result<&'static str, ApiError> {
    notifications::push_kind(kind).ok_or(ApiError::NotFound)
}

/// Saves Telegram, Teams, ntfy or another push channel.
pub async fn save_push(
    State(state): State<AppState>,
    user: CurrentUser,
    axum::extract::Path(kind): axum::extract::Path<String>,
    Json(body): Json<PushBody>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    let kind = push_kind(&kind)?;
    let saved = notifications::load_push(&state.db)
        .await?
        .into_iter()
        .find(|channel| channel.kind == kind);
    let mut settings = serde_json::Map::new();
    let mut secrets = saved
        .as_ref()
        .map(|channel| channel.secrets.clone())
        .unwrap_or_default();
    let mut changed = Vec::new();
    for spec in notifications::fields(kind) {
        let value = body
            .values
            .get(spec.id)
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        if spec.secret && value.is_empty() {
            if spec.required && !secrets.contains_key(spec.id) {
                return Err(ApiError::BadRequest(format!("Fill in {}", spec.label)));
            }
            continue;
        }
        if value.is_empty() {
            if spec.required {
                return Err(ApiError::BadRequest(format!("Fill in {}", spec.label)));
            }
            continue;
        }
        notifications::validate(kind, spec, &value).map_err(ApiError::BadRequest)?;
        if spec.secret {
            secrets.insert(spec.id.to_string(), json!(value));
            changed.push(spec.id);
        } else {
            let before = saved.as_ref().and_then(|channel| channel.get(spec.id));
            if before != Some(value.as_str()) {
                changed.push(spec.id);
            }
            settings.insert(spec.id.to_string(), json!(value));
        }
    }
    let sealed = notifications::seal_secrets(&secrets).map_err(|_| {
        ApiError::BadRequest("The token could not be saved. Check SECRET_KEY".into())
    })?;
    sqlx::query(
        r#"
        INSERT INTO notification_channels (kind, settings, secrets) VALUES ($1, $2, $3)
        ON CONFLICT (kind) DO UPDATE SET settings = $2, secrets = $3, updated_at = now()
        "#,
    )
    .bind(kind)
    .bind(serde_json::Value::Object(settings))
    .bind(sealed)
    .execute(&state.db)
    .await?;
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": kind, "fields": changed })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a push channel and its tokens.
pub async fn remove_push(
    State(state): State<AppState>,
    user: CurrentUser,
    axum::extract::Path(kind): axum::extract::Path<String>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    let kind = push_kind(&kind)?;
    sqlx::query("DELETE FROM notification_channels WHERE kind = $1")
        .bind(kind)
        .execute(&state.db)
        .await?;
    sqlx::query(
        "UPDATE notification_settings SET disabled_channels = array_remove(disabled_channels, $1)",
    )
    .bind(kind)
    .execute(&state.db)
    .await?;
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "channel": kind, "channel_action": "removed" })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends a sample message to one push channel, also when it is turned off,
/// so a wrong token shows up before the first outage.
pub async fn test_push(
    State(state): State<AppState>,
    user: CurrentUser,
    axum::extract::Path(kind): axum::extract::Path<String>,
) -> Result<Json<TestSent>, ApiError> {
    user.require("settings.notifications")?;
    let kind = push_kind(&kind)?;
    let sent = notifications::send_push_test(&state.db, kind)
        .await
        .map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    Ok(Json(TestSent { sent: vec![sent] }))
}
