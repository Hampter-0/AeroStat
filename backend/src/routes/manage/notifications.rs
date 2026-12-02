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
    }))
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

/// A sample "slower than usual" message for the first service, so you see
/// how it looks on Discord, by email and in the panel.
pub async fn test_slow(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<TestSent>, ApiError> {
    user.require("settings.notifications")?;
    let service: Option<(String, Option<f64>)> = sqlx::query_as(
        r#"
        SELECT s.id, (
            SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY response_time)::float8 FROM metrics
            WHERE service_id = s.id AND status = 'online' AND checked_at >= now() - interval '7 days'
        )
        FROM services s LEFT JOIN groups g ON g.id = s.group_id
        ORDER BY g.sort_order, s.sort_order LIMIT 1
        "#,
    )
    .fetch_optional(&state.db)
    .await?;
    let Some((id, usual)) = service else {
        return Err(ApiError::BadRequest("Add a service first".into()));
    };
    let usual = usual.map(|ms| ms.round() as i32).unwrap_or(120).max(1);
    let event = notifications::Event::ResponseSlow {
        services: vec![notifications::SlowService {
            id,
            ms: usual * 3 + 100,
            usual_ms: Some(usual),
            limit_ms: None,
        }],
    };
    let sent = notifications::send_test_event(&state.db, user.email.clone(), &event)
        .await
        .map_err(|e| ApiError::BadRequest(format!("The test could not be sent: {e}")))?;
    Ok(Json(TestSent { sent }))
}

/// Sends a sample message right away, so a wrong webhook shows up as an error.
/// Sends a sample message to Discord, Slack and the webhook, whichever are set.
pub async fn test(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<TestSent>, ApiError> {
    user.require("settings.notifications")?;
    let settings = notifications::load(&state.db).await?;
    let sent = notifications::send_test_message(&state.db, &settings)
        .await
        .map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    if sent.is_empty() {
        return Err(ApiError::BadRequest(
            "Save a Discord, Slack or webhook URL first".into(),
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
