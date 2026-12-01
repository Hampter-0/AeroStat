//! Notifications about services, incidents and maintenance. Each event goes
//! to Discord, Slack and the webhook, and by email to panel users who asked
//! for it. Every send goes into the delivery log.

use std::time::Duration;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::mailer;
use crate::site_settings;

const USER_AGENT: &str = concat!(
    "AeroStat/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Hampter-0/AeroStat)"
);

pub const EVENT_KINDS: [&str; 11] = [
    "service_down",
    "service_up",
    "service_certificate",
    "service_slow",
    "incident_created",
    "incident_updated",
    "incident_resolved",
    "maintenance_scheduled",
    "maintenance_started",
    "maintenance_completed",
    "maintenance_cancelled",
];

const RED: u32 = 0xEF4444;
const GREEN: u32 = 0x22C55E;
const YELLOW: u32 = 0xEAB308;
const BLUE: u32 = 0x3B82F6;
const GREY: u32 = 0x8B949E;

/// The same colours as the badges on the site: only critical is red,
/// minor and major are yellow.
fn severity_color(severity: &str) -> u32 {
    match severity {
        "critical" => RED,
        _ => YELLOW,
    }
}

fn severity_card(severity: &str) -> &'static str {
    match severity {
        "critical" => "red",
        _ => "amber",
    }
}

pub enum Event {
    ServiceDown {
        service_id: String,
        status_code: Option<i32>,
        /// Why the last check failed, in words.
        error: Option<String>,
        since: DateTime<Utc>,
    },
    CertificateExpiring {
        service_id: String,
        expires_at: DateTime<Utc>,
    },
    ServiceUp {
        service_id: String,
        down_since: DateTime<Utc>,
    },
    /// A group with "notify for the whole group" went down: sent once, with
    /// the service that started it and everything in the group that is down.
    GroupDown {
        group: String,
        cause: String,
        down: Vec<String>,
        status_code: Option<i32>,
        error: Option<String>,
        since: DateTime<Utc>,
    },
    /// Everything in such a group works again.
    GroupUp {
        group: String,
        down_since: DateTime<Utc>,
    },
    /// Services that started answering much slower than usual. One event for
    /// all of them, so a slow network sends one message instead of many.
    ResponseSlow {
        services: Vec<SlowService>,
    },
    ResponseNormal {
        services: Vec<String>,
    },
    IncidentCreated {
        id: i64,
        title: String,
        status: String,
        severity: String,
        message: String,
        services: Vec<String>,
    },
    IncidentUpdated {
        id: i64,
        title: String,
        status: String,
        severity: String,
        message: String,
        services: Vec<String>,
    },
    MaintenanceScheduled {
        id: i64,
        title: String,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        services: Vec<String>,
    },
    MaintenanceStarted {
        id: i64,
        title: String,
        end: DateTime<Utc>,
        services: Vec<String>,
    },
    MaintenanceCompleted {
        id: i64,
        title: String,
        services: Vec<String>,
    },
    MaintenanceCancelled {
        id: i64,
        title: String,
        message: String,
        services: Vec<String>,
    },
}

pub struct SlowService {
    pub id: String,
    pub ms: i32,
    /// The median of the week before, when there is enough history.
    pub usual_ms: Option<i32>,
    /// The service's own limit, when it has one.
    pub limit_ms: Option<i32>,
}

impl SlowService {
    /// "usually 120 ms", "limit 500 ms" or both.
    fn compared(&self) -> String {
        match (self.usual_ms, self.limit_ms) {
            (Some(usual), Some(limit)) => format!("usually {usual} ms, limit {limit} ms"),
            (Some(usual), None) => format!("usually {usual} ms"),
            (None, Some(limit)) => format!("limit {limit} ms"),
            (None, None) => "slower than usual".to_string(),
        }
    }
}

impl Event {
    pub fn kind(&self) -> &'static str {
        match self {
            Event::ServiceDown { .. } | Event::GroupDown { .. } => "service_down",
            Event::ResponseSlow { .. } | Event::ResponseNormal { .. } => "service_slow",
            Event::ServiceUp { .. } | Event::GroupUp { .. } => "service_up",
            Event::CertificateExpiring { .. } => "service_certificate",
            Event::IncidentCreated { .. } => "incident_created",
            Event::IncidentUpdated { status, .. } if status == "resolved" => "incident_resolved",
            Event::IncidentUpdated { .. } => "incident_updated",
            Event::MaintenanceScheduled { .. } => "maintenance_scheduled",
            Event::MaintenanceStarted { .. } => "maintenance_started",
            Event::MaintenanceCompleted { .. } => "maintenance_completed",
            Event::MaintenanceCancelled { .. } => "maintenance_cancelled",
        }
    }

    pub fn permission(&self) -> &'static str {
        permission_for(self.kind())
    }
}

/// The panel permission someone needs to get this kind of event by email.
pub fn permission_for(kind: &str) -> &'static str {
    if kind.starts_with("service_") {
        "services.view"
    } else if kind.starts_with("incident_") {
        "incidents.view"
    } else {
        "maintenance.view"
    }
}

pub struct NotificationSettings {
    pub discord_webhook_url: Option<String>,
    pub slack_webhook_url: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    /// The status page address from the site settings, for links and pictures.
    pub public_url: Option<String>,
    pub events: Vec<String>,
}

pub async fn load(db: &PgPool) -> anyhow::Result<NotificationSettings> {
    let row: SettingsRow = sqlx::query_as(
        "SELECT discord_webhook_url, slack_webhook_url, webhook_url, webhook_secret, events FROM notification_settings",
    )
    .fetch_one(db)
    .await?;
    Ok(NotificationSettings {
        discord_webhook_url: row.discord_webhook_url,
        slack_webhook_url: row.slack_webhook_url,
        webhook_url: row.webhook_url,
        webhook_secret: row.webhook_secret,
        public_url: site_settings::public_url(db).await,
        events: row.events,
    })
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    discord_webhook_url: Option<String>,
    slack_webhook_url: Option<String>,
    webhook_url: Option<String>,
    webhook_secret: Option<String>,
    events: Vec<String>,
}

/// Only real Discord webhooks are accepted, so this field can't be used to make
/// the server call arbitrary addresses.
pub fn is_discord_webhook(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let host_ok = matches!(
        parsed.host_str(),
        Some("discord.com" | "discordapp.com" | "canary.discord.com" | "ptb.discord.com")
    );
    parsed.scheme() == "https" && host_ok && parsed.path().starts_with("/api/webhooks/")
}

/// Sends the event in the background, so the action that caused it never waits
/// for Discord or the mail server.
pub fn notify(db: &PgPool, event: Event) {
    let db = db.clone();
    tokio::spawn(async move {
        let settings = match load(&db).await {
            Ok(settings) => settings,
            Err(e) => {
                tracing::warn!("Could not load notification settings: {e}");
                return;
            }
        };
        let image = card_image(&db, &settings, event_card(&db, &event).await).await;
        if let Err(e) = deliver_discord(&db, &settings, &event, image.clone()).await {
            tracing::warn!("Could not send a Discord notification: {e}");
        }
        deliver_hooks(&db, &settings, &event, image.clone()).await;
        if let Err(e) = deliver_email(&db, &settings, &event, image).await {
            tracing::warn!("Could not send email notifications: {e}");
        }
    });
}

async fn deliver_discord(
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
async fn deliver_hooks(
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

fn slack_payload(site: &str, content: &Content) -> Value {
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

fn webhook_payload(site: &str, kind: &str, content: &Content) -> Value {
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

/// Posts JSON to the webhook. With a secret, the X-AeroStat-Signature header
/// holds "sha256=" and the HMAC-SHA256 of the body, so the receiver can check
/// the request came from this AeroStat.
pub async fn send_webhook(url: &str, secret: Option<&str>, payload: &Value) -> anyhow::Result<()> {
    post_json(url, payload, secret, "The webhook").await
}

async fn post_json(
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
        request = request.header("x-aerostat-signature", format!("sha256={signature}"));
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

/// Mails every panel user who turned this event on and is allowed to see it.
/// Each person gets their own email, so addresses are never shared.
async fn deliver_email(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    image: Option<String>,
) -> anyhow::Result<()> {
    if mailer::config().is_none() {
        return Ok(());
    }
    let recipients: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT email FROM users
        WHERE email IS NOT NULL AND NOT suspended AND $1 = ANY(email_events)
          AND (user_is_super(id) OR $2 = ANY(user_permissions(id)))
        "#,
    )
    .bind(event.kind())
    .bind(event.permission())
    .fetch_all(db)
    .await?;
    if recipients.is_empty() {
        return Ok(());
    }

    let site = site_name(db).await;
    let times = Times::Email(site_settings::timezone(db).await);
    let content = content(db, settings, event, &times, image).await;
    let (html, text) = email_body(&site, &content, settings);
    for (to,) in recipients {
        let email = mailer::Email {
            to: to.clone(),
            subject: format!("[{site}] {}", content.title),
            html: html.clone(),
            text: text.clone(),
            site_name: site.clone(),
        };
        send_logged_email(db, event.kind(), &content.title, email).await;
    }
    Ok(())
}

async fn test_record(
    db: &PgPool,
    channel: &'static str,
    title: &str,
    target: String,
    payload: Value,
    result: &anyhow::Result<()>,
) {
    crate::deliveries::record(
        db,
        crate::deliveries::Delivery {
            channel,
            kind: "test",
            title,
            target,
            payload,
        },
        result,
        None,
    )
    .await;
}

/// Sends a notification email and saves it in the delivery log. Only for
/// notifications: security emails hold links and codes and are never logged.
pub async fn send_logged_email(db: &PgPool, kind: &str, title: &str, email: mailer::Email) {
    let payload = json!({
        "to": email.to,
        "subject": email.subject,
        "html": email.html,
        "text": email.text,
        "site_name": email.site_name,
    });
    let to = email.to.clone();
    let result = mailer::send(email).await;
    if let Err(e) = &result {
        tracing::warn!("Could not email {to}: {e}");
    }
    crate::deliveries::record(
        db,
        crate::deliveries::Delivery {
            channel: "email",
            kind,
            title,
            target: to,
            payload,
        },
        &result,
        None,
    )
    .await;
}

/// Sends one event as a test: to the Discord webhook when there is one and by
/// email to the person who asked. Returns where it went.
pub async fn send_test_event(
    db: &PgPool,
    email: Option<String>,
    event: &Event,
) -> anyhow::Result<Vec<&'static str>> {
    let settings = load(db).await?;
    let site = site_name(db).await;
    let mut sent = Vec::new();

    if let Some(webhook) = settings.discord_webhook_url.as_deref() {
        let image = card_image(db, &settings, event_card(db, event).await).await;
        let mut message = content(db, &settings, event, &Times::Discord, image).await;
        message.title = format!("Test: {}", message.title);
        let title = message.title.clone();
        let payload = discord_embed(&site, message);
        let result = send_discord(webhook, &payload).await;
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        test_record(
            db,
            "discord",
            &title,
            "Discord".to_string(),
            payload,
            &result,
        )
        .await;
        if let Some(error) = failed {
            anyhow::bail!("{error}");
        }
        sent.push("Discord");
    }

    let times = Times::Email(site_settings::timezone(db).await);
    let mut plain = content(db, &settings, event, &times, None).await;
    plain.title = format!("Test: {}", plain.title);

    if let Some(url) = settings.slack_webhook_url.as_deref() {
        let payload = slack_payload(&site, &plain);
        let result = send_slack(url, &payload).await;
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        test_record(
            db,
            "slack",
            &plain.title,
            "Slack".to_string(),
            payload,
            &result,
        )
        .await;
        if let Some(error) = failed {
            anyhow::bail!("{error}");
        }
        sent.push("Slack");
    }

    if let Some(url) = settings.webhook_url.as_deref() {
        let payload = webhook_payload(&site, event.kind(), &plain);
        let result = send_webhook(url, settings.webhook_secret.as_deref(), &payload).await;
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        let target = crate::deliveries::host_of(url);
        test_record(db, "webhook", &plain.title, target, payload, &result).await;
        if let Some(error) = failed {
            anyhow::bail!("{error}");
        }
        sent.push("your webhook");
    }

    if let (Some(to), Some(_)) = (email, mailer::config()) {
        let (html, text) = email_body(&site, &plain, &settings);
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {}", plain.title),
            html,
            text,
            site_name: site.clone(),
        };
        send_logged_email(db, "test", &plain.title, email).await;
        sent.push("email");
    }

    Ok(sent)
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

async fn site_name(db: &PgPool) -> String {
    site_settings::all(db)
        .await
        .ok()
        .and_then(|mut values| values.remove(site_settings::SITE_NAME))
        .unwrap_or_else(|| "AeroStat".to_string())
}

async fn service_names(db: &PgPool, ids: &[String]) -> Vec<String> {
    if ids.is_empty() {
        return Vec::new();
    }
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, name FROM services WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(db)
            .await
            .unwrap_or_default();
    ids.iter()
        .map(|id| {
            rows.iter()
                .find(|(row_id, _)| row_id == id)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| id.clone())
        })
        .collect()
}

/// The affected services as people read them on the status page: "All" when
/// every service is picked, a group's name when the whole group is picked,
/// and otherwise the services one by one.
async fn affected_labels(db: &PgPool, ids: &[String]) -> Vec<String> {
    if ids.is_empty() {
        return Vec::new();
    }
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT s.id, s.name, g.name FROM services s LEFT JOIN groups g ON g.id = s.group_id ORDER BY g.sort_order, s.sort_order",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    if rows.is_empty() {
        return service_names(db, ids).await;
    }

    let picked = |id: &String| ids.contains(id);
    if rows.len() > 1 && rows.iter().all(|(id, _, _)| picked(id)) {
        return vec!["All".to_string()];
    }

    let mut groups: Vec<(String, Vec<(&String, &String)>)> = Vec::new();
    for (id, name, group) in &rows {
        let group = group.clone().unwrap_or_else(|| "Other".to_string());
        match groups.iter_mut().find(|(existing, _)| *existing == group) {
            Some((_, members)) => members.push((id, name)),
            None => groups.push((group, vec![(id, name)])),
        }
    }

    let mut labels = Vec::new();
    for (group, members) in &groups {
        let hit: Vec<&String> = members
            .iter()
            .filter(|(id, _)| picked(id))
            .map(|(_, name)| *name)
            .collect();
        if hit.is_empty() {
            continue;
        }
        if members.len() > 1 && hit.len() == members.len() {
            labels.push(group.clone());
        } else {
            labels.extend(hit.into_iter().cloned());
        }
    }
    labels
}

fn link(settings: &NotificationSettings, path: &str) -> Option<String> {
    settings
        .public_url
        .as_deref()
        .map(|base| format!("{}{}", base.trim_end_matches('/'), path))
}

/// The picture shown with a message. The frontend draws it at /og/card/<id>.
struct Card {
    icon: &'static str,
    color: &'static str,
    headline: String,
    subline: String,
}

/// Saves the card and returns its address. Stored once, so the picture keeps
/// showing what happened when the message was sent, not today's status.
async fn card_image(db: &PgPool, settings: &NotificationSettings, card: Card) -> Option<String> {
    settings.public_url.as_ref()?;
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes[..]);
    let id = hex::encode(bytes);
    let saved = sqlx::query(
        "INSERT INTO share_cards (id, icon, color, headline, subline) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&id)
    .bind(card.icon)
    .bind(card.color)
    .bind(card.headline.chars().take(200).collect::<String>())
    .bind(card.subline.chars().take(200).collect::<String>())
    .execute(db)
    .await;
    if let Err(e) = saved {
        tracing::warn!("Could not save the picture for a notification: {e}");
        return None;
    }
    link(settings, &format!("/og/card/{id}"))
}

async fn event_card(db: &PgPool, event: &Event) -> Card {
    let times = Times::Email(site_settings::timezone(db).await);
    match event {
        Event::ServiceDown {
            service_id, since, ..
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            Card {
                icon: "cross",
                color: "red",
                headline: format!("{name} is down"),
                subline: format!("Down since {}", times.format(*since)),
            }
        }
        Event::ServiceUp {
            service_id,
            down_since,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            Card {
                icon: "check",
                color: "green",
                headline: format!("{name} is back up"),
                subline: format!("It was down for {}", duration_text(seconds)),
            }
        }
        Event::GroupDown { group, since, .. } => Card {
            icon: "cross",
            color: "red",
            headline: format!("{group} is down"),
            subline: format!("Down since {}", times.format(*since)),
        },
        Event::GroupUp { group, down_since } => {
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            Card {
                icon: "check",
                color: "green",
                headline: format!("{group} is back up"),
                subline: format!("It was down for {}", duration_text(seconds)),
            }
        }
        Event::CertificateExpiring {
            service_id,
            expires_at,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            Card {
                icon: "alert",
                color: "amber",
                headline: format!("Certificate of {name} runs out soon"),
                subline: format!("Valid until {}", times.format(*expires_at)),
            }
        }
        Event::ResponseSlow { services } => {
            let ids: Vec<String> = services.iter().map(|service| service.id.clone()).collect();
            let labels = affected_labels(db, &ids).await;
            let subline = match services.as_slice() {
                [only] => format!("{} ms, {}", only.ms, only.compared()),
                _ => format!(
                    "{} services, up to {} ms",
                    services.len(),
                    services.iter().map(|s| s.ms).max().unwrap_or(0)
                ),
            };
            Card {
                icon: "alert",
                color: "amber",
                headline: slow_headline(&labels, services.len()),
                subline,
            }
        }
        Event::ResponseNormal { services } => Card {
            icon: "check",
            color: "green",
            headline: "Response times are back to normal".to_string(),
            subline: affected_labels(db, services).await.join(", "),
        },
        Event::IncidentCreated {
            title,
            status,
            severity,
            ..
        } => Card {
            icon: "alert",
            color: severity_card(severity),
            headline: title.clone(),
            subline: format!("New incident, {}", capitalize(status)),
        },
        Event::IncidentUpdated { title, status, .. } if status == "resolved" => Card {
            icon: "check",
            color: "green",
            headline: title.clone(),
            subline: "Incident, resolved".to_string(),
        },
        Event::IncidentUpdated {
            title,
            status,
            severity,
            ..
        } => Card {
            icon: "alert",
            color: severity_card(severity),
            headline: title.clone(),
            subline: format!("Ongoing incident, {}", capitalize(status)),
        },
        Event::MaintenanceScheduled {
            title, start, end, ..
        } => Card {
            icon: "wrench",
            color: "amber",
            headline: title.clone(),
            subline: format!(
                "Scheduled maintenance, {} to {}",
                times.format(*start),
                times.format(*end)
            ),
        },
        Event::MaintenanceStarted { title, end, .. } => Card {
            icon: "wrench",
            color: "blue",
            headline: title.clone(),
            subline: format!("Ongoing maintenance, until {}", times.format(*end)),
        },
        Event::MaintenanceCompleted { title, .. } => Card {
            icon: "check",
            color: "green",
            headline: title.clone(),
            subline: "Completed maintenance".to_string(),
        },
        Event::MaintenanceCancelled { title, .. } => Card {
            icon: "wrench",
            color: "grey",
            headline: title.clone(),
            subline: "Cancelled maintenance".to_string(),
        },
    }
}

async fn test_card(db: &PgPool) -> Card {
    Card {
        icon: "check",
        color: "green",
        headline: "Notifications are working".to_string(),
        subline: site_name(db).await,
    }
}

/// Discord shows `<t:…>` in each reader's own time zone; an email gets the
/// time zone of the status page.
enum Times {
    Discord,
    Email(Tz),
}

impl Times {
    fn format(&self, at: DateTime<Utc>) -> String {
        match self {
            Times::Discord => format!("<t:{}:f>", at.timestamp()),
            Times::Email(tz) => at
                .with_timezone(tz)
                .format("%-d %b %Y, %H:%M %Z")
                .to_string(),
        }
    }
}

fn duration_text(seconds: i64) -> String {
    let minutes = (seconds + 59) / 60;
    if minutes < 60 {
        return format!("{minutes} min");
    }
    let hours = minutes / 60;
    let rest = minutes % 60;
    if hours < 24 {
        return format!("{hours} h {rest} min");
    }
    format!("{} d {} h", hours / 24, hours % 24)
}

/// "API responds slower than usual", "Websites respond …" for a whole group,
/// "API and Websites respond …".
fn slow_headline(labels: &[String], services: usize) -> String {
    match labels {
        [] => "Response times are higher than usual".to_string(),
        [one] if one == "All" => "All services respond slower than usual".to_string(),
        [one] if services > 1 => format!("{one} respond slower than usual"),
        [one] => format!("{one} responds slower than usual"),
        [rest @ .., last] => format!("{} and {last} respond slower than usual", rest.join(", ")),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

struct Field {
    name: String,
    value: String,
    inline: bool,
}

fn field(name: &str, value: String, inline: bool) -> Field {
    Field {
        name: name.to_string(),
        value,
        inline,
    }
}

/// What a message says, before it is shaped for Discord or email.
struct Content {
    title: String,
    description: String,
    color: u32,
    url: Option<String>,
    image: Option<String>,
    fields: Vec<Field>,
}

/// "200 or 204" for the codes a service is expected to answer with.
async fn expected_codes(db: &PgPool, service_id: &str) -> Option<String> {
    let codes: Vec<i32> = sqlx::query_scalar("SELECT expected_status FROM services WHERE id = $1")
        .bind(service_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()?;
    if codes.is_empty() {
        return None;
    }
    let texts: Vec<String> = codes.iter().map(|code| code.to_string()).collect();
    Some(texts.join(" or "))
}

/// Why a service is down, in words, from its last failed check.
async fn down_reason(
    db: &PgPool,
    service_id: &str,
    status_code: Option<i32>,
    error: &Option<String>,
) -> String {
    let wrong_status = error
        .as_deref()
        .map(|text| text.starts_with("It answered with status"))
        .unwrap_or(true);
    match (status_code, expected_codes(db, service_id).await, error) {
        (Some(code), Some(expected), _) if wrong_status => {
            format!("It answered with status {code} instead of {expected}.")
        }
        (_, _, Some(text)) => text.clone(),
        (Some(code), _, None) => format!("It answered with status {code}."),
        (None, _, None) => "It did not answer.".to_string(),
    }
}

async fn content(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    times: &Times,
    image: Option<String>,
) -> Content {
    let mut fields: Vec<Field> = Vec::new();

    let (title, description, color, url, services) = match event {
        Event::ServiceDown {
            service_id,
            status_code,
            error,
            since,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let reason = down_reason(db, service_id, *status_code, error).await;
            if let Some(url) = link(settings, &format!("/manage/services/{service_id}")) {
                fields.push(field("Check log", url, false));
            }
            (
                format!("{name} is down"),
                format!("{reason} Down since {}.", times.format(*since)),
                RED,
                link(settings, "/"),
                Vec::new(),
            )
        }
        Event::ServiceUp {
            service_id,
            down_since,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            (
                format!("{name} is back up"),
                format!("It was down for {}.", duration_text(seconds)),
                GREEN,
                link(settings, "/"),
                Vec::new(),
            )
        }
        Event::GroupDown {
            group,
            cause,
            down,
            status_code,
            error,
            since,
        } => {
            let cause_name = service_names(db, std::slice::from_ref(cause))
                .await
                .remove(0);
            let reason = down_reason(db, cause, *status_code, error).await;
            let names = service_names(db, down).await;
            fields.push(field("Services down", names.join(", "), false));
            if let Some(url) = link(settings, &format!("/manage/services/{cause}")) {
                fields.push(field("Check log", url, false));
            }
            (
                format!("{group} is down"),
                format!(
                    "{cause_name}: {reason} Down since {}.",
                    times.format(*since)
                ),
                RED,
                link(settings, "/"),
                Vec::new(),
            )
        }
        Event::GroupUp { group, down_since } => {
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            (
                format!("{group} is back up"),
                format!(
                    "All services are up and running again. It was down for {}.",
                    duration_text(seconds)
                ),
                GREEN,
                link(settings, "/"),
                Vec::new(),
            )
        }
        Event::CertificateExpiring {
            service_id,
            expires_at,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let days = (*expires_at - Utc::now()).num_days().max(0);
            let left = match days {
                0 => "less than a day".to_string(),
                1 => "1 day".to_string(),
                _ => format!("{days} days"),
            };
            (
                format!("Certificate of {name} runs out soon"),
                format!(
                    "The HTTPS certificate is valid until {}, {left} from now. Renew it before then, or visitors get a security warning and the check fails.",
                    times.format(*expires_at)
                ),
                YELLOW,
                link(settings, "/"),
                Vec::new(),
            )
        }
        Event::ResponseSlow { services } => {
            let ids: Vec<String> = services.iter().map(|service| service.id.clone()).collect();
            let names = service_names(db, &ids).await;
            let mut lines: Vec<String> = Vec::new();
            for (service, name) in services.iter().zip(names.iter()).take(10) {
                lines.push(format!(
                    "{name}: {} ms, {}.",
                    service.ms,
                    service.compared()
                ));
            }
            if services.len() > 10 {
                lines.push(format!("And {} more.", services.len() - 10));
            }
            (
                slow_headline(&affected_labels(db, &ids).await, ids.len()),
                lines.join("\n"),
                YELLOW,
                link(settings, "/"),
                ids,
            )
        }
        Event::ResponseNormal { services } => (
            "Response times are back to normal".to_string(),
            "They answer about as fast as usual again.".to_string(),
            GREEN,
            link(settings, "/"),
            services.clone(),
        ),
        Event::IncidentCreated {
            id,
            title,
            status,
            severity,
            message,
            services,
        } => {
            fields.push(field("Status", capitalize(status), true));
            fields.push(field("Severity", capitalize(severity), true));
            (
                format!("New incident: {title}"),
                message.clone(),
                severity_color(severity),
                link(settings, &format!("/incidents/{id}")),
                services.clone(),
            )
        }
        Event::IncidentUpdated {
            id,
            title,
            status,
            severity,
            message,
            services,
        } => {
            if status == "resolved" {
                (
                    format!("Incident resolved: {title}"),
                    message.clone(),
                    GREEN,
                    link(settings, &format!("/incidents/{id}")),
                    services.clone(),
                )
            } else {
                fields.push(field("Status", capitalize(status), true));
                (
                    format!("Incident update: {title}"),
                    message.clone(),
                    severity_color(severity),
                    link(settings, &format!("/incidents/{id}")),
                    services.clone(),
                )
            }
        }
        Event::MaintenanceScheduled {
            id,
            title,
            start,
            end,
            services,
        } => (
            format!("Maintenance planned: {title}"),
            format!("From {} to {}.", times.format(*start), times.format(*end)),
            YELLOW,
            link(settings, &format!("/maintenance/{id}")),
            services.clone(),
        ),
        Event::MaintenanceStarted {
            id,
            title,
            end,
            services,
        } => (
            format!("Maintenance started: {title}"),
            format!("Planned to end at {}.", times.format(*end)),
            BLUE,
            link(settings, &format!("/maintenance/{id}")),
            services.clone(),
        ),
        Event::MaintenanceCompleted {
            id,
            title,
            services,
        } => (
            format!("Maintenance completed: {title}"),
            "Everything should work normally again.".to_string(),
            GREEN,
            link(settings, &format!("/maintenance/{id}")),
            services.clone(),
        ),
        Event::MaintenanceCancelled {
            id,
            title,
            message,
            services,
        } => (
            format!("Maintenance cancelled: {title}"),
            message.clone(),
            GREY,
            link(settings, &format!("/maintenance/{id}")),
            services.clone(),
        ),
    };

    let names = affected_labels(db, &services).await;
    if !names.is_empty() {
        fields.push(field("Affected services", names.join(", "), false));
    }

    Content {
        title: title.chars().take(256).collect(),
        description: description.chars().take(2000).collect(),
        color,
        url,
        image,
        fields,
    }
}

async fn test_content(db: &PgPool, settings: &NotificationSettings, channel: &str) -> Content {
    Content {
        title: "Notifications are working".to_string(),
        description: format!(
            "This {channel} will get a message when a service goes down or comes back, and when an incident or maintenance is posted."
        ),
        color: GREEN,
        url: link(settings, "/"),
        image: card_image(db, settings, test_card(db).await).await,
        fields: Vec::new(),
    }
}

fn discord_embed(site: &str, content: Content) -> Value {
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

/// The "Send test message" button: a sample to Discord, Slack and the
/// webhook, whichever are set. Stops at the first one that refuses.
pub async fn send_test_message(
    db: &PgPool,
    settings: &NotificationSettings,
) -> anyhow::Result<Vec<&'static str>> {
    let site = site_name(db).await;
    let content = test_content(db, settings, "channel").await;
    let title = content.title.clone();
    let mut sent = Vec::new();
    let targets: [(&'static str, Option<&str>); 3] = [
        ("discord", settings.discord_webhook_url.as_deref()),
        ("slack", settings.slack_webhook_url.as_deref()),
        ("webhook", settings.webhook_url.as_deref()),
    ];
    for (channel, url) in targets {
        let Some(url) = url else {
            continue;
        };
        let (payload, target, name) = match channel {
            "discord" => (
                discord_embed(&site, test_content(db, settings, "channel").await),
                "Discord".to_string(),
                "Discord",
            ),
            "slack" => (slack_payload(&site, &content), "Slack".to_string(), "Slack"),
            _ => (
                webhook_payload(&site, "test", &content),
                crate::deliveries::host_of(url),
                "the webhook",
            ),
        };
        let result = match channel {
            "discord" => send_discord(url, &payload).await,
            "slack" => send_slack(url, &payload).await,
            _ => send_webhook(url, settings.webhook_secret.as_deref(), &payload).await,
        };
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        crate::deliveries::record(
            db,
            crate::deliveries::Delivery {
                channel,
                kind: "test",
                title: &title,
                target,
                payload,
            },
            &result,
            None,
        )
        .await;
        if let Some(error) = failed {
            anyhow::bail!("{name} refused the message: {error}");
        }
        sent.push(name);
    }
    Ok(sent)
}

/// A sample email for the "Send test email" button.
pub async fn test_email(db: &PgPool, to: String) -> anyhow::Result<mailer::Email> {
    let settings = load(db).await?;
    let site = site_name(db).await;
    let content = test_content(db, &settings, "address").await;
    let (html, text) = email_body(&site, &content, &settings);
    Ok(mailer::Email {
        to,
        subject: format!("[{site}] {}", content.title),
        html,
        text,
        site_name: site,
    })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A plain HTML email that also reads well in clients that block images.
fn email_body(site: &str, content: &Content, settings: &NotificationSettings) -> (String, String) {
    let color = format!("#{:06X}", content.color);
    let title = escape(&content.title);
    let description = escape(&content.description).replace('\n', "<br>");

    let mut image_row = String::new();
    if let Some(image) = &content.image {
        let img = format!(
            r#"<img src="{}" alt="{title}" width="560" style="display:block;width:100%;height:auto;border:0">"#,
            escape(image)
        );
        let linked = match &content.url {
            Some(url) => format!(r#"<a href="{}">{img}</a>"#, escape(url)),
            None => img,
        };
        image_row =
            format!(r#"<tr><td style="border-bottom:1px solid #e2e8f0">{linked}</td></tr>"#);
    }

    let mut fields_html = String::new();
    if !content.fields.is_empty() {
        let rows: String = content
            .fields
            .iter()
            .map(|f| {
                format!(
                    r#"<tr><td style="padding:8px 16px 8px 0;border-top:1px solid #e2e8f0;font-size:13px;color:#64748b;width:1%;white-space:nowrap;vertical-align:top">{}</td><td style="padding:8px 0;border-top:1px solid #e2e8f0;font-size:14px;color:#0f172a;word-break:break-word;overflow-wrap:anywhere">{}</td></tr>"#,
                    escape(&f.name),
                    escape(&f.value)
                )
            })
            .collect();
        fields_html = format!(
            r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="margin:0 0 24px;border-bottom:1px solid #e2e8f0">{rows}</table>"#
        );
    }

    let mut button = String::new();
    if let Some(url) = &content.url {
        button = format!(
            r#"<a href="{}" style="display:inline-block;padding:10px 18px;border-radius:8px;background:#0f172a;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none">View on the status page</a>"#,
            escape(url)
        );
    }

    let mut manage = String::new();
    if let Some(url) = link(settings, "/manage/profile") {
        manage = format!(
            r#" <a href="{}" style="color:#64748b">Change your notifications</a>"#,
            escape(&url)
        );
    }

    let html = format!(
        r#"<!doctype html>
<html>
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"></head>
<body style="margin:0;padding:0;background:#f4f6f8;font-family:-apple-system,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#0f172a">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f4f6f8;padding:32px 16px">
<tr><td align="center">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:560px;background:#ffffff;border:1px solid #e2e8f0;border-radius:12px;overflow:hidden">
<tr><td style="height:4px;background:{color};font-size:0;line-height:0">&nbsp;</td></tr>
{image_row}
<tr><td style="padding:28px 32px">
<h1 style="margin:0 0 12px;font-size:20px;line-height:1.3;color:#0f172a">{title}</h1>
<p style="margin:0 0 24px;font-size:15px;line-height:1.6;color:#334155">{description}</p>
{fields_html}{button}
</td></tr>
</table>
<p style="max-width:560px;margin:16px auto 0;font-size:12px;line-height:1.5;color:#64748b">You get this email because you turned on email notifications on {site_html}.{manage}</p>
</td></tr>
</table>
</body>
</html>"#,
        site_html = escape(site),
    );

    let mut text = format!("{}\n\n{}\n", content.title, content.description);
    for f in &content.fields {
        text.push_str(&format!("\n{}: {}", f.name, f.value));
    }
    if !content.fields.is_empty() {
        text.push('\n');
    }
    if let Some(url) = &content.url {
        text.push_str(&format!("\nView on the status page: {url}\n"));
    }
    text.push_str(&format!(
        "\n--\nYou get this email because you turned on email notifications on {site}."
    ));
    if let Some(url) = link(settings, "/manage/profile") {
        text.push_str(&format!("\nChange your notifications: {url}"));
    }
    (html, text)
}

/// Called after every check. Sends "down" once the set number of checks in a
/// row failed (two by default, so a single hiccup stays quiet) and "up" on the
/// first good check after such an outage.
type RecentCheck = (String, DateTime<Utc>, Option<i32>, Option<String>);

pub async fn after_check(db: &PgPool, service_id: &str) {
    let needed = crate::site_settings::down_after_checks(db).await.max(1) as usize;
    let rows: Vec<RecentCheck> = match sqlx::query_as(
        "SELECT status, checked_at, status_code, error FROM metrics WHERE service_id = $1 ORDER BY checked_at DESC LIMIT $2",
    )
    .bind(service_id)
    .bind(needed as i64 + 1)
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!("Could not read recent checks for {service_id}: {e}");
            return;
        }
    };
    let offline = |index: usize| {
        rows.get(index)
            .map(|row| row.0 == "offline")
            .unwrap_or(false)
    };
    let online = |index: usize| {
        rows.get(index)
            .map(|row| row.0 == "online")
            .unwrap_or(false)
    };

    let all_offline = |from: usize, to: usize| (from..to).all(offline);
    let group = together_group(db, service_id).await;

    if all_offline(0, needed) && (rows.len() <= needed || online(needed)) {
        let since = rows[needed - 1].1;
        if let Some(group) = group {
            group_went_down(db, &group, service_id, needed, &rows[0], since).await;
            return;
        }
        notify(
            db,
            Event::ServiceDown {
                service_id: service_id.to_string(),
                status_code: rows[0].2,
                error: rows[0].3.clone(),
                since,
            },
        );
    } else if all_offline(0, needed) {
        if let Some(group) = group {
            resend_if_due(db, &group, service_id, needed, &rows[0]).await;
        }
    } else if online(0) && all_offline(1, needed + 1) {
        if let Some(group) = group {
            group_maybe_up(db, &group, needed).await;
            return;
        }
        let since: Option<(Option<DateTime<Utc>>,)> = sqlx::query_as(
            r#"
            SELECT MIN(checked_at) FROM metrics
            WHERE service_id = $1 AND status = 'offline'
              AND checked_at > COALESCE(
                  (SELECT MAX(checked_at) FROM metrics WHERE service_id = $1 AND status = 'online' AND checked_at < $2),
                  '-infinity'::timestamptz)
            "#,
        )
        .bind(service_id)
        .bind(rows[0].1)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        let down_since = since.and_then(|(at,)| at).unwrap_or(rows[needed].1);
        notify(
            db,
            Event::ServiceUp {
                service_id: service_id.to_string(),
                down_since,
            },
        );
    }
}

/// A group that has "notify for the whole group" on.
#[derive(sqlx::FromRow)]
struct TogetherGroup {
    id: String,
    name: String,
    resend_minutes: Option<i32>,
}

async fn together_group(db: &PgPool, service_id: &str) -> Option<TogetherGroup> {
    sqlx::query_as(
        r#"
        SELECT g.id, g.name, g.resend_minutes FROM services s
        JOIN groups g ON g.id = s.group_id
        WHERE s.id = $1 AND g.notify_together
        "#,
    )
    .bind(service_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
}

/// Services in the group whose last `needed` checks all failed.
async fn down_in_group(db: &PgPool, group_id: &str, needed: usize) -> Vec<String> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT s.id FROM services s
        CROSS JOIN LATERAL (
            SELECT COUNT(*) AS checks, bool_and(status = 'offline') AS failed
            FROM (
                SELECT status FROM metrics WHERE service_id = s.id
                ORDER BY checked_at DESC LIMIT $2
            ) recent
        ) r
        WHERE s.group_id = $1 AND r.checks >= $2 AND r.failed
        ORDER BY s.sort_order, s.name
        "#,
    )
    .bind(group_id)
    .bind(needed as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter().map(|(id,)| id).collect()
}

/// The first service to go down claims the group, so services that fail at
/// the same moment still send one message.
async fn group_went_down(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
    since: DateTime<Utc>,
) {
    let claimed = sqlx::query(
        "UPDATE groups SET down_since = $2, last_notified_at = now() WHERE id = $1 AND down_since IS NULL",
    )
    .bind(&group.id)
    .bind(since)
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .unwrap_or(false);
    if claimed {
        send_group_down(db, group, service_id, needed, last, since).await;
    }
}

async fn send_group_down(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
    since: DateTime<Utc>,
) {
    let mut down = down_in_group(db, &group.id, needed).await;
    if !down.iter().any(|id| id == service_id) {
        down.insert(0, service_id.to_string());
    }
    notify(
        db,
        Event::GroupDown {
            group: group.name.clone(),
            cause: service_id.to_string(),
            down,
            status_code: last.2,
            error: last.3.clone(),
            since,
        },
    );
}

/// While the group stays down, repeats the message every `resend_minutes`.
async fn resend_if_due(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
) {
    let Some(minutes) = group.resend_minutes.filter(|minutes| *minutes > 0) else {
        return;
    };
    let due: Option<(DateTime<Utc>,)> = sqlx::query_as(
        r#"
        UPDATE groups SET last_notified_at = now()
        WHERE id = $1 AND down_since IS NOT NULL
          AND last_notified_at <= now() - make_interval(mins => $2)
        RETURNING down_since
        "#,
    )
    .bind(&group.id)
    .bind(minutes)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if let Some((since,)) = due {
        send_group_down(db, group, service_id, needed, last, since).await;
    }
}

/// Sends "back up" once nothing in the group is down any more.
async fn group_maybe_up(db: &PgPool, group: &TogetherGroup, needed: usize) {
    if !down_in_group(db, &group.id, needed).await.is_empty() {
        return;
    }
    let cleared: Option<(DateTime<Utc>,)> = sqlx::query_as(
        "UPDATE groups g SET down_since = NULL, last_notified_at = NULL FROM (SELECT id, down_since AS was FROM groups WHERE id = $1 AND down_since IS NOT NULL FOR UPDATE) old WHERE g.id = old.id RETURNING old.was",
    )
    .bind(&group.id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if let Some((down_since,)) = cleared {
        notify(
            db,
            Event::GroupUp {
                group: group.name.clone(),
                down_since,
            },
        );
    }
}

#[derive(sqlx::FromRow)]
struct MaintenanceRow {
    id: i64,
    title: String,
    scheduled_start: DateTime<Utc>,
    scheduled_end: DateTime<Utc>,
    affected_services: Option<Vec<String>>,
}

/// Sends "started" and "completed" when a maintenance window begins or ends.
/// Windows that passed more than ten minutes ago are marked without a message,
/// so a restart after downtime doesn't flood the channel.
pub fn spawn_maintenance_watcher(db: PgPool) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = check_maintenance(&db).await {
                tracing::warn!("Maintenance notifications failed: {e}");
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

async fn check_maintenance(db: &PgPool) -> anyhow::Result<()> {
    let started: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET start_notified = true
        WHERE NOT start_notified AND status <> 'cancelled' AND scheduled_start <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(db)
    .await?;
    for row in started {
        let fresh = Utc::now() - row.scheduled_start < chrono::Duration::minutes(10);
        if fresh && row.scheduled_end > Utc::now() {
            notify(
                db,
                Event::MaintenanceStarted {
                    id: row.id,
                    title: row.title,
                    end: row.scheduled_end,
                    services: row.affected_services.unwrap_or_default(),
                },
            );
        }
    }

    let ended: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET end_notified = true
        WHERE NOT end_notified AND status <> 'cancelled' AND scheduled_end <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(db)
    .await?;
    for row in ended {
        if Utc::now() - row.scheduled_end < chrono::Duration::minutes(10) {
            notify(
                db,
                Event::MaintenanceCompleted {
                    id: row.id,
                    title: row.title,
                    services: row.affected_services.unwrap_or_default(),
                },
            );
        }
    }
    Ok(())
}

/// Email-only notices for people who run the panel. They never go to Discord,
/// since a channel is often public.
pub const ADMIN_EVENT_KINDS: [&str; 5] = [
    "admin_backup_failed",
    "admin_update_available",
    "admin_account_locked",
    "admin_users",
    "admin_security",
];

/// The permission someone needs to get an admin notice. None means super
/// users only, for changes to who can do everything.
pub fn admin_permission(kind: &str) -> Option<&'static str> {
    match kind {
        "admin_backup_failed" => Some("system.backups"),
        "admin_update_available" => Some("system.view"),
        "admin_account_locked" | "admin_users" => Some("users.view"),
        _ => None,
    }
}

pub struct AdminNotice {
    pub kind: &'static str,
    pub title: String,
    pub description: String,
    pub fields: Vec<(&'static str, String)>,
    /// A page in the panel, like "/manage/users".
    pub path: &'static str,
    /// Whoever caused it doesn't get an email about their own action.
    pub actor: Option<i64>,
}

/// Mails the notice, in the background, to everyone who turned it on and may
/// see it.
pub fn notify_admins(db: &PgPool, notice: AdminNotice) {
    let db = db.clone();
    tokio::spawn(async move {
        if mailer::config().is_none() {
            return;
        }
        if let Err(e) = deliver_admin(&db, notice).await {
            tracing::warn!("Could not send an admin email: {e}");
        }
    });
}

fn admin_color(kind: &str) -> u32 {
    match kind {
        "admin_update_available" => BLUE,
        "admin_users" => GREY,
        _ => RED,
    }
}

async fn deliver_admin(db: &PgPool, notice: AdminNotice) -> anyhow::Result<()> {
    let recipients: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT email FROM users
        WHERE email IS NOT NULL AND NOT suspended AND $1 = ANY(email_events) AND id IS DISTINCT FROM $3
          AND (user_is_super(id) OR ($2::text IS NOT NULL AND $2 = ANY(user_permissions(id))))
        "#,
    )
    .bind(notice.kind)
    .bind(admin_permission(notice.kind))
    .bind(notice.actor)
    .fetch_all(db)
    .await?;
    if recipients.is_empty() {
        return Ok(());
    }

    let settings = load(db).await?;
    let site = site_name(db).await;
    let color = admin_color(notice.kind);
    let content = Content {
        title: notice.title.chars().take(256).collect(),
        description: notice.description.chars().take(2000).collect(),
        color,
        url: link(&settings, notice.path),
        image: None,
        fields: notice
            .fields
            .into_iter()
            .map(|(name, value)| field(name, value, true))
            .collect(),
    };
    let (html, text) = email_body(&site, &content, &settings);
    let html = html.replace("View on the status page", "Open the panel");
    let text = text.replace("View on the status page", "Open the panel");
    for (to,) in recipients {
        let email = mailer::Email {
            to: to.clone(),
            subject: format!("[{site}] {}", content.title),
            html: html.clone(),
            text: text.clone(),
            site_name: site.clone(),
        };
        send_logged_email(db, notice.kind, &content.title, email).await;
    }
    Ok(())
}
