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
mod push;
mod subscribers;
mod testing;

pub use admin::*;
use cards::*;
pub use channels::*;
use content::*;
pub use email::*;
pub use groups::*;
pub use maintenance::*;
pub use push::*;
pub use testing::*;

const USER_AGENT: &str = concat!(
    "AeroStatus/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Hampter-0/AeroStatus)"
);

pub const EVENT_KINDS: [&str; 12] = [
    "service_down",
    "service_up",
    "service_certificate",
    "service_slow",
    "service_limits",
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

#[derive(Clone)]
pub enum Event {
    ServiceDown {
        service_id: String,
        status_code: Option<i32>,
        /// Why the last check failed, in words.
        error: Option<String>,
        since: DateTime<Utc>,
        /// A reminder while it stays down, not the first message.
        repeat: bool,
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
        repeat: bool,
    },
    /// Everything in such a group works again.
    GroupUp {
        group: String,
        down_since: DateTime<Utc>,
    },
    /// Services that started answering slower than their limit. One event for
    /// all of them, so a slow network sends one message instead of many.
    ResponseSlow {
        services: Vec<SlowService>,
    },
    ResponseNormal {
        services: Vec<String>,
    },
    /// A server reached one or more of its limits. One line per figure.
    ServerLimit {
        service_id: String,
        lines: Vec<String>,
    },
    ServerNormal {
        service_id: String,
        lines: Vec<String>,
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

#[derive(Clone)]
pub struct SlowService {
    pub id: String,
    /// The median of the checks that were above the limit.
    pub ms: i32,
    /// The service's own limit.
    pub limit_ms: i32,
}

impl Event {
    pub fn kind(&self) -> &'static str {
        match self {
            Event::ServiceDown { .. } | Event::GroupDown { .. } => "service_down",
            Event::ResponseSlow { .. } | Event::ResponseNormal { .. } => "service_slow",
            Event::ServerLimit { .. } | Event::ServerNormal { .. } => "service_limits",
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
            Event::ServerLimit { .. } => "server_limit",
            Event::ServerNormal { .. } => "server_normal",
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

#[derive(Clone)]
pub struct NotificationSettings {
    pub discord_webhook_url: Option<String>,
    pub slack_webhook_url: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    /// The status page address from the site settings, for links and pictures.
    pub public_url: Option<String>,
    /// The name of an extra status page, for its own subscribers. None uses
    /// the site name.
    pub page_name: Option<String>,
    pub events: Vec<String>,
    /// Own wording per message, see notification_templates.
    pub templates: Value,
    /// Channels turned off with their switch: "discord", "slack", "webhook"
    /// and "email", and the push kinds like "telegram".
    pub disabled_channels: Vec<String>,
    /// Telegram, Teams, ntfy and the others. After `load` only those that are
    /// on and set up completely.
    pub push: Vec<PushChannel>,
}

pub const CHANNELS: [&str; 12] = [
    "discord",
    "slack",
    "webhook",
    "email",
    "telegram",
    "teams",
    "ntfy",
    "gotify",
    "pushover",
    "matrix",
    "signal",
    "pagerduty",
];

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
    settings.drop_off_channels();
    Ok(settings)
}

impl NotificationSettings {
    fn off(&self, name: &str) -> bool {
        self.disabled_channels.iter().any(|c| c == name)
    }

    /// Forgets channels that are turned off, so nothing is sent to them.
    fn drop_off_channels(&mut self) {
        if self.off("discord") {
            self.discord_webhook_url = None;
        }
        if self.off("slack") {
            self.slack_webhook_url = None;
        }
        if self.off("webhook") {
            self.webhook_url = None;
        }
        let disabled = self.disabled_channels.clone();
        self.push
            .retain(|channel| channel.ready() && !disabled.iter().any(|c| c == channel.kind));
    }

    /// Keeps only the channels in `allowed`, for services that send to some
    /// channels only.
    fn only_channels(&mut self, allowed: &[String]) {
        for channel in CHANNELS {
            if !allowed.iter().any(|c| c == channel) && !self.off(channel) {
                self.disabled_channels.push(channel.to_string());
            }
        }
        self.drop_off_channels();
    }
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
        page_name: None,
        events: row.events,
        templates: row.templates,
        disabled_channels: row.disabled_channels,
        push: load_push(db).await?,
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

/// The channels the services of this event send to, together. None when one
/// of them sends to every channel, or the event has no services.
async fn allowed_channels(db: &PgPool, event: &Event) -> Option<Vec<String>> {
    let ids: Vec<String> = match event {
        Event::ServiceDown { service_id, .. }
        | Event::ServiceUp { service_id, .. }
        | Event::CertificateExpiring { service_id, .. }
        | Event::ServerLimit { service_id, .. }
        | Event::ServerNormal { service_id, .. } => vec![service_id.clone()],
        Event::ResponseSlow { services } => services.iter().map(|s| s.id.clone()).collect(),
        Event::ResponseNormal { services }
        | Event::IncidentCreated { services, .. }
        | Event::IncidentUpdated { services, .. }
        | Event::MaintenanceScheduled { services, .. }
        | Event::MaintenanceStarted { services, .. }
        | Event::MaintenanceCompleted { services, .. }
        | Event::MaintenanceCancelled { services, .. } => services.clone(),
        Event::GroupDown { group, .. } | Event::GroupUp { group, .. } => {
            let rows: Vec<(Option<Vec<String>>,)> = sqlx::query_as(
                "SELECT s.notify_channels FROM services s JOIN groups g ON g.id = s.group_id WHERE g.name = $1",
            )
            .bind(group)
            .fetch_all(db)
            .await
            .ok()?;
            return channel_union(rows);
        }
    };
    if ids.is_empty() {
        return None;
    }
    let rows: Vec<(Option<Vec<String>>,)> =
        sqlx::query_as("SELECT notify_channels FROM services WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_all(db)
            .await
            .ok()?;
    channel_union(rows)
}

fn channel_union(rows: Vec<(Option<Vec<String>>,)>) -> Option<Vec<String>> {
    if rows.is_empty() {
        return None;
    }
    let mut all: Vec<String> = Vec::new();
    for (channels,) in rows {
        for channel in channels? {
            if !all.contains(&channel) {
                all.push(channel);
            }
        }
    }
    Some(all)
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
        let mut team = settings.clone();
        if let Some(allowed) = allowed_channels(&db, &event).await {
            team.only_channels(&allowed);
        }
        if let Err(e) = deliver_discord(&db, &team, &event, image.clone()).await {
            tracing::warn!("Could not send a Discord notification: {e}");
        }
        deliver_hooks(&db, &team, &event, image.clone()).await;
        deliver_push(&db, &team, &event, image.clone()).await;
        if let Err(e) = deliver_email(&db, &team, &event, image.clone()).await {
            tracing::warn!("Could not send email notifications: {e}");
        }
        if let Err(e) = subscribers::deliver(&db, &settings, &event).await {
            tracing::warn!("Could not email subscribers: {e}");
        }
    });
}

pub async fn site_name(db: &PgPool) -> String {
    site_settings::site_name(db).await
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

/// "API: degraded performance", with a group's name for a whole group and
/// "API and Websites: degraded performance" for more.
fn slow_headline(labels: &[String]) -> String {
    headline(labels, "degraded performance", "Degraded performance")
}

/// "API: performance back to normal", like slow_headline.
fn normal_headline(labels: &[String]) -> String {
    headline(
        labels,
        "performance back to normal",
        "Performance back to normal",
    )
}

fn headline(labels: &[String], what: &str, alone: &str) -> String {
    match labels {
        [] => alone.to_string(),
        [one] if one == "All" => format!("All services: {what}"),
        [one] => format!("{one}: {what}"),
        [rest @ .., last] => format!("{} and {last}: {what}", rest.join(", ")),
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
