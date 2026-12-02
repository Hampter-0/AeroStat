//! Notifications about services, incidents and maintenance. Each event goes
//! to Discord, Slack and the webhook, and by email to panel users who asked
//! for it. Every send goes into the delivery log.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::mailer;
use crate::notification_templates;
use crate::site_settings;

mod admin;
mod cards;
mod channels;
mod content;
mod email;
mod groups;
mod maintenance;
mod testing;

pub use admin::*;
use cards::*;
pub use channels::*;
use content::*;
pub use email::*;
pub use groups::*;
pub use maintenance::*;
pub use testing::*;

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
const ORANGE: u32 = 0xF97316;
const BLUE: u32 = 0x3B82F6;
const GREY: u32 = 0x8B949E;

/// The same colours as the badges on the site: minor is yellow, major
/// orange and critical red.
fn severity_color(severity: &str) -> u32 {
    match severity {
        "critical" => RED,
        "major" => ORANGE,
        _ => YELLOW,
    }
}

fn severity_card(severity: &str) -> &'static str {
    match severity {
        "critical" => "red",
        "major" => "orange",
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

    /// Which template in notification_templates this event uses.
    pub fn template_id(&self) -> &'static str {
        match self {
            Event::ServiceDown { .. } => "service_down",
            Event::ServiceUp { .. } => "service_up",
            Event::GroupDown { .. } => "group_down",
            Event::GroupUp { .. } => "group_up",
            Event::CertificateExpiring { .. } => "certificate",
            Event::ResponseSlow { .. } => "response_slow",
            Event::ResponseNormal { .. } => "response_normal",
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
    /// Own wording per message, see notification_templates.
    pub templates: Value,
    /// Channels turned off with their switch: "discord", "slack", "webhook"
    /// and "email".
    pub disabled_channels: Vec<String>,
}

pub const CHANNELS: [&str; 4] = ["discord", "slack", "webhook", "email"];

impl NotificationSettings {
    /// Notification emails are on. Account emails like reset links are
    /// always sent.
    pub fn email_on(&self) -> bool {
        !self.disabled_channels.iter().any(|c| c == "email")
    }
}

/// The settings for sending: a channel that is turned off counts as not set
/// up, so nothing is sent to it.
pub async fn load(db: &PgPool) -> anyhow::Result<NotificationSettings> {
    let mut settings = load_saved(db).await?;
    let off = |name: &str| settings.disabled_channels.iter().any(|c| c == name);
    if off("discord") {
        settings.discord_webhook_url = None;
    }
    if off("slack") {
        settings.slack_webhook_url = None;
    }
    if off("webhook") {
        settings.webhook_url = None;
    }
    Ok(settings)
}

/// The settings as saved, also for channels that are turned off.
pub async fn load_saved(db: &PgPool) -> anyhow::Result<NotificationSettings> {
    let row: SettingsRow = sqlx::query_as(
        "SELECT discord_webhook_url, slack_webhook_url, webhook_url, webhook_secret, events, templates, disabled_channels FROM notification_settings",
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
        templates: row.templates,
        disabled_channels: row.disabled_channels,
    })
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    discord_webhook_url: Option<String>,
    slack_webhook_url: Option<String>,
    webhook_url: Option<String>,
    webhook_secret: Option<String>,
    events: Vec<String>,
    templates: Value,
    disabled_channels: Vec<String>,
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
        if !notification_templates::is_enabled(&settings.templates, event.template_id()) {
            return;
        }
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

pub async fn site_name(db: &PgPool) -> String {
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

#[derive(Clone)]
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
#[derive(Clone)]
struct Content {
    title: String,
    description: String,
    color: u32,
    url: Option<String>,
    image: Option<String>,
    fields: Vec<Field>,
    /// The template's own email, when it has one.
    email: notification_templates::EmailParts,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
