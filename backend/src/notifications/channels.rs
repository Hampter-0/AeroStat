//! Sending to Discord, Slack and your own webhook.

use super::*;

pub(super) async fn deliver_discord(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    image: Option<String>,
) -> anyhow::Result<()> {
    if !settings.events.iter().any(|kind| kind == event.kind()) {
        return Ok(());
    }
    let Some(webhook) = settings.discord_webhook_url.as_deref() else {
        return Ok(());
    };
    let site = site_name(db).await;
    let content = content(db, settings, event, &Times::Discord, image).await;
    let title = content.title.clone();
    let payload = discord_embed(&site, content);
    let result = send_discord(webhook, &payload).await;
    crate::deliveries::record(
        db,
        crate::deliveries::Delivery {
            channel: "discord",
            kind: event.kind(),
            title: &title,
            target: "Discord".to_string(),
            payload,
        },
        &result,
        None,
    )
    .await;
    result
}

/// Slack and the webhook, for the same events as Discord.
pub(super) async fn deliver_hooks(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    image: Option<String>,
) {
    if !settings.events.iter().any(|kind| kind == event.kind()) {
        return;
    }
    if settings.slack_webhook_url.is_none() && settings.webhook_url.is_none() {
        return;
    }
    let site = site_name(db).await;
    let times = Times::Email(site_settings::timezone(db).await);
    let content = content(db, settings, event, &times, image).await;
    if let Some(url) = settings.slack_webhook_url.as_deref() {
        let payload = slack_payload(&site, &content);
        let result = send_slack(url, &payload).await;
        if let Err(e) = &result {
            tracing::warn!("Could not send a Slack notification: {e}");
        }
        crate::deliveries::record(
            db,
            crate::deliveries::Delivery {
                channel: "slack",
                kind: event.kind(),
                title: &content.title,
                target: "Slack".to_string(),
                payload,
            },
            &result,
            None,
        )
        .await;
    }
    if let Some(url) = settings.webhook_url.as_deref() {
        let payload = webhook_payload(&site, event.kind(), &content);
        let result = send_webhook(url, settings.webhook_secret.as_deref(), &payload).await;
        if let Err(e) = &result {
            tracing::warn!("Could not send to the webhook: {e}");
        }
        crate::deliveries::record(
            db,
            crate::deliveries::Delivery {
                channel: "webhook",
                kind: event.kind(),
                title: &content.title,
                target: crate::deliveries::host_of(url),
                payload,
            },
            &result,
            None,
        )
        .await;
    }
}

pub(super) fn slack_payload(site: &str, content: &Content) -> Value {
    let fields: Vec<Value> = content
        .fields
        .iter()
        .map(|f| json!({ "title": f.name, "value": f.value, "short": f.inline }))
        .collect();
    let mut attachment = json!({
        "color": format!("#{:06X}", content.color),
        "title": content.title,
        "text": content.description,
        "fields": fields,
        "footer": site,
        "ts": Utc::now().timestamp(),
    });
    if let Some(url) = &content.url {
        attachment["title_link"] = json!(url);
    }
    if let Some(image) = &content.image {
        attachment["image_url"] = json!(image);
    }
    json!({ "text": content.title, "attachments": [attachment] })
}

pub(super) fn webhook_payload(site: &str, kind: &str, content: &Content) -> Value {
    let fields: Vec<Value> = content
        .fields
        .iter()
        .map(|f| json!({ "name": f.name, "value": f.value }))
        .collect();
    json!({
        "event": kind,
        "title": content.title,
        "description": content.description,
        "color": format!("#{:06X}", content.color),
        "url": content.url,
        "image": content.image,
        "fields": fields,
        "site": site,
        "sent_at": Utc::now().to_rfc3339(),
    })
}

/// Only Slack's own incoming webhooks are accepted for the Slack field.
pub fn is_slack_webhook(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("hooks.slack.com")
        && parsed.path().starts_with("/services/")
}

pub async fn send_slack(webhook: &str, payload: &Value) -> anyhow::Result<()> {
    post_json(webhook, payload, None, "Slack").await
}

/// Posts JSON to the webhook. With a secret, the X-AeroStatus-Signature header
/// holds "sha256=" and the HMAC-SHA256 of the body, so the receiver can check
/// the request came from this AeroStatus.
pub async fn send_webhook(url: &str, secret: Option<&str>, payload: &Value) -> anyhow::Result<()> {
    post_json(url, payload, secret, "The webhook").await
}

pub(super) async fn post_json(
    url: &str,
    payload: &Value,
    secret: Option<&str>,
    who: &str,
) -> anyhow::Result<()> {
    use hmac::{Hmac, KeyInit, Mac};
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()?;
    let body = serde_json::to_vec(payload)?;
    let mut request = client.post(url).header("content-type", "application/json");
    if let Some(secret) = secret.filter(|secret| !secret.is_empty()) {
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes())
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        mac.update(&body);
        let signature = hex::encode(mac.finalize().into_bytes());
        let signature = format!("sha256={signature}");
        // The second one is the name from before 0.48, for receivers that check it.
        request = request
            .header("x-aerostatus-signature", &signature)
            .header("x-aerostat-signature", &signature);
    }
    let response = request.body(body).send().await?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        anyhow::bail!(
            "{who} answered {status}: {}",
            text.chars().take(200).collect::<String>()
        );
    }
    Ok(())
}

/// Posts to the webhook and returns Discord's error text if it refuses.
pub async fn send_discord(webhook: &str, payload: &Value) -> anyhow::Result<()> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()?;
    let response = client.post(webhook).json(payload).send().await?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!(
            "Discord answered {status}: {}",
            body.chars().take(200).collect::<String>()
        );
    }
    Ok(())
}

pub(super) fn discord_embed(site: &str, content: Content) -> Value {
    let fields: Vec<Value> = content
        .fields
        .iter()
        .map(|f| json!({ "name": f.name, "value": f.value, "inline": f.inline }))
        .collect();
    let mut embed = json!({
        "title": content.title,
        "description": content.description,
        "color": content.color,
        "fields": fields,
        "footer": { "text": site },
        "timestamp": Utc::now().to_rfc3339(),
    });
    if let Some(url) = content.url {
        embed["url"] = json!(url);
    }
    if let Some(image) = content.image {
        embed["image"] = json!({ "url": image });
    }
    json!({ "username": site, "embeds": [embed] })
}
