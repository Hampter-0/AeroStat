//! Telegram, Microsoft Teams, ntfy, Gotify, Pushover, Matrix, Signal and
//! PagerDuty.
//! Each kind has a few fields. The plain ones are saved as JSON, the tokens
//! sealed together in one encrypted text, and the panel never gets them back.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Map;

use super::*;

pub const PUSH_KINDS: [&str; 8] = [
    "telegram",
    "teams",
    "ntfy",
    "gotify",
    "pushover",
    "matrix",
    "signal",
    "pagerduty",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Check {
    /// An http or https address.
    Url,
    /// One line of text.
    Text,
    /// A whole number, like a Telegram topic.
    Number,
}

pub struct FieldSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub secret: bool,
    pub required: bool,
    pub check: Check,
}

const fn field_spec(
    id: &'static str,
    label: &'static str,
    secret: bool,
    required: bool,
    check: Check,
) -> FieldSpec {
    FieldSpec {
        id,
        label,
        secret,
        required,
        check,
    }
}

const TELEGRAM: [FieldSpec; 3] = [
    field_spec("bot_token", "Bot token", true, true, Check::Text),
    field_spec("chat_id", "Chat ID", false, true, Check::Text),
    field_spec("thread_id", "Topic ID", false, false, Check::Number),
];
const TEAMS: [FieldSpec; 1] = [field_spec(
    "webhook_url",
    "Workflow URL",
    true,
    true,
    Check::Url,
)];
const NTFY: [FieldSpec; 3] = [
    field_spec("server_url", "Server", false, false, Check::Url),
    field_spec("topic", "Topic", false, true, Check::Text),
    field_spec("access_token", "Access token", true, false, Check::Text),
];
const GOTIFY: [FieldSpec; 2] = [
    field_spec("server_url", "Server", false, true, Check::Url),
    field_spec("app_token", "App token", true, true, Check::Text),
];
const PUSHOVER: [FieldSpec; 3] = [
    field_spec("user_key", "User key", true, true, Check::Text),
    field_spec("app_token", "API token", true, true, Check::Text),
    field_spec("device", "Device", false, false, Check::Text),
];
const MATRIX: [FieldSpec; 3] = [
    field_spec("homeserver_url", "Homeserver", false, true, Check::Url),
    field_spec("room_id", "Room ID", false, true, Check::Text),
    field_spec("access_token", "Access token", true, true, Check::Text),
];
const SIGNAL: [FieldSpec; 3] = [
    field_spec("api_url", "signal-cli REST API", false, true, Check::Url),
    field_spec("number", "Sender number", false, true, Check::Text),
    field_spec("recipients", "Recipients", false, true, Check::Text),
];
const PAGERDUTY: [FieldSpec; 1] = [field_spec(
    "routing_key",
    "Integration key",
    true,
    true,
    Check::Text,
)];

pub fn fields(kind: &str) -> &'static [FieldSpec] {
    match kind {
        "telegram" => &TELEGRAM,
        "teams" => &TEAMS,
        "ntfy" => &NTFY,
        "gotify" => &GOTIFY,
        "pushover" => &PUSHOVER,
        "matrix" => &MATRIX,
        "signal" => &SIGNAL,
        "pagerduty" => &PAGERDUTY,
        _ => &[],
    }
}

/// The name in messages and the delivery log.
pub fn kind_name(kind: &str) -> &'static str {
    match kind {
        "telegram" => "Telegram",
        "teams" => "Microsoft Teams",
        "ntfy" => "ntfy",
        "gotify" => "Gotify",
        "pushover" => "Pushover",
        "matrix" => "Matrix",
        "signal" => "Signal",
        "pagerduty" => "PagerDuty",
        _ => "this channel",
    }
}

pub fn push_kind(kind: &str) -> Option<&'static str> {
    PUSH_KINDS.iter().copied().find(|known| *known == kind)
}

/// One channel as saved, with its tokens opened.
#[derive(Clone)]
pub struct PushChannel {
    pub kind: &'static str,
    pub settings: Map<String, Value>,
    pub secrets: Map<String, Value>,
}

impl PushChannel {
    pub fn get(&self, id: &str) -> Option<&str> {
        self.settings
            .get(id)
            .or_else(|| self.secrets.get(id))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// Every required field has a value.
    pub fn ready(&self) -> bool {
        fields(self.kind)
            .iter()
            .filter(|spec| spec.required)
            .all(|spec| self.get(spec.id).is_some())
    }

    /// Where messages go, for the delivery log. Never a token.
    pub fn target(&self) -> String {
        let host = |id: &str| self.get(id).map(crate::deliveries::host_of);
        let shown = match self.kind {
            "ntfy" => Some(format!(
                "{}/{}",
                host("server_url").unwrap_or_else(|| "ntfy.sh".to_string()),
                self.get("topic").unwrap_or_default()
            )),
            "gotify" => host("server_url"),
            "matrix" => self.get("room_id").map(str::to_string),
            "signal" => host("api_url"),
            _ => None,
        };
        shown.unwrap_or_else(|| kind_name(self.kind).to_string())
    }
}

#[derive(sqlx::FromRow)]
struct ChannelRow {
    kind: String,
    settings: Value,
    secrets: Option<String>,
}

fn open_secrets(sealed: Option<&str>) -> Map<String, Value> {
    let Some(sealed) = sealed else {
        return Map::new();
    };
    match crate::two_factor::decrypt(sealed) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(e) => {
            tracing::warn!("Could not open the saved channel tokens: {e}");
            Map::new()
        }
    }
}

pub fn seal_secrets(secrets: &Map<String, Value>) -> anyhow::Result<Option<String>> {
    if secrets.is_empty() {
        return Ok(None);
    }
    Ok(Some(crate::two_factor::encrypt(&serde_json::to_vec(
        secrets,
    )?)?))
}

/// Every saved channel, also those turned off or not finished.
pub async fn load_push(db: &PgPool) -> anyhow::Result<Vec<PushChannel>> {
    let rows: Vec<ChannelRow> =
        sqlx::query_as("SELECT kind, settings, secrets FROM notification_channels")
            .fetch_all(db)
            .await?;
    let mut channels = Vec::new();
    for row in rows {
        let Some(kind) = push_kind(&row.kind) else {
            continue;
        };
        channels.push(PushChannel {
            kind,
            settings: row.settings.as_object().cloned().unwrap_or_default(),
            secrets: open_secrets(row.secrets.as_deref()),
        });
    }
    channels.sort_by_key(|channel| PUSH_KINDS.iter().position(|kind| *kind == channel.kind));
    Ok(channels)
}

/// What these channels get. Saved in the delivery log without any token, so
/// "Send again" uses the channel as it is set up now.
#[derive(Serialize, Deserialize, Clone)]
pub struct PushMessage {
    pub title: String,
    pub text: String,
    pub url: Option<String>,
    /// Down and critical messages ask the app for a louder alert.
    pub urgent: bool,
    pub site: String,
    /// What PagerDuty does with it: open or close the alert with this key.
    /// Messages without one don't go to PagerDuty.
    #[serde(default)]
    pub alert: Option<Alert>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Alert {
    pub key: String,
    pub resolve: bool,
}

/// Down and up open and close one alert per service or group, an incident
/// opens one until it is resolved.
pub(super) fn alert_for(event: &Event) -> Option<Alert> {
    let alert = |key: String, resolve: bool| Some(Alert { key, resolve });
    match event {
        Event::ServiceDown { service_id, .. } => alert(format!("service-{service_id}"), false),
        Event::ServiceUp { service_id, .. } => alert(format!("service-{service_id}"), true),
        Event::GroupDown { group, .. } => alert(format!("group-{group}"), false),
        Event::GroupUp { group, .. } => alert(format!("group-{group}"), true),
        Event::IncidentCreated { id, status, .. } | Event::IncidentUpdated { id, status, .. } => {
            alert(format!("incident-{id}"), status == "resolved")
        }
        _ => None,
    }
}

impl PushMessage {
    pub(super) fn from_content(site: &str, content: &Content, urgent: bool) -> PushMessage {
        let mut text = content.description.trim().to_string();
        for field in &content.fields {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("{}: {}", field.name, field.value));
        }
        PushMessage {
            title: content.title.clone(),
            text,
            url: content.url.clone(),
            urgent,
            site: site.to_string(),
            alert: None,
        }
    }

    fn plain(&self) -> String {
        let mut out = self.title.clone();
        if !self.text.is_empty() {
            out.push_str("\n\n");
            out.push_str(&self.text);
        }
        if let Some(url) = &self.url {
            out.push_str("\n\n");
            out.push_str(url);
        }
        out
    }

    fn html(&self) -> String {
        let mut out = format!("<b>{}</b>", escape(&self.title));
        if !self.text.is_empty() {
            out.push_str("\n\n");
            out.push_str(&escape(&self.text));
        }
        if let Some(url) = &self.url {
            out.push_str(&format!(
                "\n\n<a href=\"{}\">Open the status page</a>",
                escape(url)
            ));
        }
        out
    }
}

/// Down messages and critical incidents.
pub(super) fn is_urgent(event: &Event) -> bool {
    match event {
        Event::ServiceDown { .. } | Event::GroupDown { .. } => true,
        Event::IncidentCreated { severity, .. } | Event::IncidentUpdated { severity, .. } => {
            severity == "critical"
        }
        _ => false,
    }
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .dns_resolver(Arc::new(crate::services::address_guard::GuardedResolver))
        .build()?)
}

/// Sends the request and turns a refusal into an error with the answer. The
/// URL is left out of errors, since some hold a token.
async fn finish(request: reqwest::RequestBuilder, who: &str) -> anyhow::Result<()> {
    let response = request
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("{who} could not be reached: {}", e.without_url()))?;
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

fn base(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

pub async fn send_push(channel: &PushChannel, message: &PushMessage) -> anyhow::Result<()> {
    if !channel.ready() {
        anyhow::bail!("{} is not set up completely", kind_name(channel.kind));
    }
    let client = client()?;
    let value = |id: &str| channel.get(id).unwrap_or_default().to_string();
    let who = kind_name(channel.kind);
    if channel.kind == "pagerduty" {
        return send_pagerduty(&client, &value("routing_key"), message).await;
    }
    let request = match channel.kind {
        "telegram" => {
            let mut body = json!({
                "chat_id": value("chat_id"),
                "text": cut(&message.html(), 4000),
                "parse_mode": "HTML",
                "link_preview_options": { "is_disabled": true },
            });
            if let Some(thread) = channel
                .get("thread_id")
                .and_then(|id| id.parse::<i64>().ok())
            {
                body["message_thread_id"] = json!(thread);
            }
            let url = format!(
                "https://api.telegram.org/bot{}/sendMessage",
                value("bot_token")
            );
            client.post(url).json(&body)
        }
        "teams" => client.post(value("webhook_url")).json(&teams_card(message)),
        "ntfy" => {
            let server = channel
                .get("server_url")
                .map(base)
                .unwrap_or_else(|| "https://ntfy.sh".to_string());
            let mut body = json!({
                "topic": value("topic"),
                "title": cut(&message.title, 250),
                "message": cut(&message.text, 4000),
                "priority": if message.urgent { 5 } else { 3 },
            });
            if let Some(url) = &message.url {
                body["click"] = json!(url);
            }
            let mut request = client.post(server).json(&body);
            if let Some(token) = channel.get("access_token") {
                request = request.bearer_auth(token);
            }
            request
        }
        "gotify" => {
            let mut body = json!({
                "title": cut(&message.title, 250),
                "message": cut(&message.text, 4000),
                "priority": if message.urgent { 8 } else { 5 },
            });
            if let Some(url) = &message.url {
                body["extras"] = json!({ "client::notification": { "click": { "url": url } } });
            }
            client
                .post(format!("{}/message", base(&value("server_url"))))
                .header("X-Gotify-Key", value("app_token"))
                .json(&body)
        }
        "pushover" => {
            let mut body = json!({
                "token": value("app_token"),
                "user": value("user_key"),
                "title": cut(&message.title, 250),
                "message": cut(&message.text, 1000),
                "priority": if message.urgent { 1 } else { 0 },
            });
            if message.text.is_empty() {
                body["message"] = json!(cut(&message.title, 1000));
            }
            if let Some(url) = &message.url {
                body["url"] = json!(url);
                body["url_title"] = json!("Open the status page");
            }
            if let Some(device) = channel.get("device") {
                body["device"] = json!(device);
            }
            client
                .post("https://api.pushover.net/1/messages.json")
                .json(&body)
        }
        "matrix" => {
            let transaction = crate::subscribers::new_token();
            let room = value("room_id");
            let mut url = reqwest::Url::parse(&base(&value("homeserver_url")))?;
            url.path_segments_mut()
                .map_err(|_| anyhow::anyhow!("The homeserver address is not valid"))?
                .pop_if_empty()
                .extend([
                    "_matrix",
                    "client",
                    "v3",
                    "rooms",
                    room.as_str(),
                    "send",
                    "m.room.message",
                    transaction.as_str(),
                ]);
            let body = json!({
                "msgtype": "m.text",
                "body": message.plain(),
                "format": "org.matrix.custom.html",
                "formatted_body": message.html().replace('\n', "<br>"),
            });
            client
                .put(url)
                .bearer_auth(value("access_token"))
                .json(&body)
        }
        "signal" => {
            let recipients: Vec<String> = value("recipients")
                .split([',', ' ', '\n'])
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect();
            client
                .post(format!("{}/v2/send", base(&value("api_url"))))
                .json(&json!({
                    "message": message.plain(),
                    "number": value("number"),
                    "recipients": recipients,
                }))
        }
        _ => anyhow::bail!("Unknown channel"),
    };
    finish(request, who).await
}

fn pagerduty_event(
    routing_key: &str,
    message: &PushMessage,
    alert: &Alert,
    severity: &str,
) -> Value {
    let action = if alert.resolve { "resolve" } else { "trigger" };
    let mut body = json!({
        "routing_key": routing_key,
        "event_action": action,
        // Keeps the old name, so an alert opened before the rename still closes.
        "dedup_key": format!("aerostat-{}", alert.key),
        "payload": {
            "summary": cut(&message.title, 1024),
            "source": message.site,
            "severity": severity,
            "custom_details": { "message": message.text },
        },
    });
    if let Some(url) = &message.url {
        body["links"] = json!([{ "href": url, "text": "Open the status page" }]);
    }
    body
}

/// Opens or closes an alert through the Events API. A message without an
/// alert is a test: it opens one and closes it right away.
async fn send_pagerduty(
    client: &reqwest::Client,
    routing_key: &str,
    message: &PushMessage,
) -> anyhow::Result<()> {
    const ENQUEUE: &str = "https://events.pagerduty.com/v2/enqueue";
    let severity = if message.urgent {
        "critical"
    } else {
        "warning"
    };
    let Some(alert) = &message.alert else {
        let mut test = Alert {
            key: "test".into(),
            resolve: false,
        };
        let open = pagerduty_event(routing_key, message, &test, "info");
        finish(client.post(ENQUEUE).json(&open), "PagerDuty").await?;
        test.resolve = true;
        let close = pagerduty_event(routing_key, message, &test, "info");
        return finish(client.post(ENQUEUE).json(&close), "PagerDuty").await;
    };
    let body = pagerduty_event(routing_key, message, alert, severity);
    finish(client.post(ENQUEUE).json(&body), "PagerDuty").await
}

/// An Adaptive Card, which the Workflows app in Teams posts in a channel.
fn teams_card(message: &PushMessage) -> Value {
    let mut title = json!({
        "type": "TextBlock",
        "text": message.title,
        "weight": "Bolder",
        "size": "Medium",
        "wrap": true,
    });
    if message.urgent {
        title["color"] = json!("Attention");
    }
    let mut body = vec![title];
    if !message.text.is_empty() {
        body.push(json!({ "type": "TextBlock", "text": message.text, "wrap": true }));
    }
    body.push(json!({
        "type": "TextBlock",
        "text": message.site,
        "isSubtle": true,
        "size": "Small",
        "wrap": true,
    }));
    let mut card = json!({
        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
        "type": "AdaptiveCard",
        "version": "1.4",
        "body": body,
    });
    if let Some(url) = &message.url {
        card["actions"] =
            json!([{ "type": "Action.OpenUrl", "title": "Open the status page", "url": url }]);
    }
    json!({
        "type": "message",
        "attachments": [{
            "contentType": "application/vnd.microsoft.card.adaptive",
            "content": card,
        }],
    })
}

/// Teams Workflows and the old Office connectors post from these hosts, so the
/// field can't be pointed at other servers.
pub fn is_teams_webhook(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or_default();
    parsed.scheme() == "https"
        && (host.ends_with(".logic.azure.com")
            || host.ends_with(".powerplatform.com")
            || host.ends_with(".webhook.office.com"))
}

/// Checks one field. Returns the error text to show.
pub fn validate(kind: &str, spec: &FieldSpec, value: &str) -> Result<(), String> {
    let label = spec.label;
    if value.len() > 2000 {
        return Err(format!("{label} is too long"));
    }
    match spec.check {
        Check::Url => {
            let valid = reqwest::Url::parse(value)
                .map(|parsed| {
                    matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some()
                })
                .unwrap_or(false);
            if !valid {
                return Err(format!("{label} must start with http:// or https://"));
            }
            crate::services::address_guard::check_url(value)
                .map_err(|_| format!("{label} points to an address that is blocked"))?;
        }
        Check::Number => {
            if value.parse::<i64>().is_err() {
                return Err(format!("{label} must be a number"));
            }
        }
        Check::Text => {
            if value.contains(['\n', '\r']) && spec.id != "recipients" {
                return Err(format!("{label} must be one line"));
            }
        }
    }
    match (kind, spec.id) {
        ("teams", "webhook_url") if !is_teams_webhook(value) => Err(
            "Paste the URL of a Teams workflow, it is on logic.azure.com or powerplatform.com"
                .into(),
        ),
        ("ntfy", "topic")
            if !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                || value.len() > 64 =>
        {
            Err("The topic can have letters, numbers, - and _, up to 64".into())
        }
        ("matrix", "room_id") if !value.starts_with('!') || !value.contains(':') => {
            Err("The room ID looks like !abc123:matrix.org, see Room settings → Advanced".into())
        }
        ("signal", "number") if !is_phone(value) => {
            Err("The sender number starts with + and the country code".into())
        }
        ("telegram", "bot_token") if !value.contains(':') => {
            Err("The bot token looks like 123456:ABC-DEF, from @BotFather".into())
        }
        _ => Ok(()),
    }
}

fn is_phone(value: &str) -> bool {
    value.starts_with('+') && value.len() >= 8 && value[1..].chars().all(|c| c.is_ascii_digit())
}

/// Sends the event to every push channel that is on and allowed.
pub(super) async fn deliver_push(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    image: Option<String>,
) {
    if settings.push.is_empty() || !settings.events.iter().any(|kind| kind == event.kind()) {
        return;
    }
    let site = site_name(db).await;
    let times = Times::Email(site_settings::timezone(db).await);
    let content = content(db, settings, event, &times, image).await;
    let mut message = PushMessage::from_content(&site, &content, is_urgent(event));
    message.alert = alert_for(event);
    for channel in &settings.push {
        if channel.kind == "pagerduty" && message.alert.is_none() {
            continue;
        }
        let result = send_push(channel, &message).await;
        if let Err(e) = &result {
            tracing::warn!("Could not send to {}: {e:#}", kind_name(channel.kind));
        }
        crate::deliveries::record(
            db,
            crate::deliveries::Delivery {
                channel: channel.kind,
                kind: event.kind(),
                title: &message.title,
                target: channel.target(),
                payload: json!(message),
            },
            &result,
            None,
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: &str, id: &str) -> &'static FieldSpec {
        fields(kind).iter().find(|spec| spec.id == id).unwrap()
    }

    #[test]
    fn checks_teams_hosts() {
        assert!(is_teams_webhook(
            "https://prod-12.westeurope.logic.azure.com:443/workflows/abc"
        ));
        assert!(is_teams_webhook(
            "https://abc.environment.api.powerplatform.com/powerautomate/x"
        ));
        assert!(!is_teams_webhook("https://example.com/logic.azure.com"));
        assert!(!is_teams_webhook("http://prod.logic.azure.com/x"));
    }

    #[test]
    fn checks_fields() {
        assert!(validate("ntfy", spec("ntfy", "topic"), "alerts_1").is_ok());
        assert!(validate("ntfy", spec("ntfy", "topic"), "no spaces").is_err());
        assert!(validate("matrix", spec("matrix", "room_id"), "!abc:matrix.org").is_ok());
        assert!(validate("matrix", spec("matrix", "room_id"), "#room:matrix.org").is_err());
        assert!(validate("signal", spec("signal", "number"), "+31612345678").is_ok());
        assert!(validate("signal", spec("signal", "number"), "0612345678").is_err());
        assert!(validate("telegram", spec("telegram", "thread_id"), "12").is_ok());
        assert!(validate("telegram", spec("telegram", "thread_id"), "x").is_err());
        assert!(validate("gotify", spec("gotify", "server_url"), "ftp://x").is_err());
        assert!(validate(
            "gotify",
            spec("gotify", "server_url"),
            "http://169.254.169.254/"
        )
        .is_err());
    }

    #[test]
    fn ready_needs_required_fields() {
        let mut channel = PushChannel {
            kind: "gotify",
            settings: Map::new(),
            secrets: Map::new(),
        };
        assert!(!channel.ready());
        channel
            .settings
            .insert("server_url".into(), json!("https://push.example.com"));
        channel.secrets.insert("app_token".into(), json!("abc"));
        assert!(channel.ready());
        assert_eq!(channel.target(), "push.example.com");
    }

    #[test]
    fn alerts_open_and_close_per_service() {
        let down = Event::ServiceDown {
            service_id: "api".into(),
            status_code: None,
            error: None,
            since: Utc::now(),
            repeat: false,
        };
        let up = Event::ServiceUp {
            service_id: "api".into(),
            down_since: Utc::now(),
        };
        let open = alert_for(&down).unwrap();
        let close = alert_for(&up).unwrap();
        assert_eq!(open.key, close.key);
        assert!(!open.resolve && close.resolve);
        assert!(alert_for(&Event::ResponseNormal { services: vec![] }).is_none());
    }

    #[test]
    fn messages_are_escaped_and_cut() {
        let message = PushMessage {
            title: "A <b> & co".into(),
            text: "Down".into(),
            url: Some("https://status.example.com/?a=1&b=2".into()),
            urgent: true,
            site: "Status".into(),
            alert: None,
        };
        let html = message.html();
        assert!(html.starts_with("<b>A &lt;b&gt; &amp; co</b>"));
        assert!(html.contains("a=1&amp;b=2"));
        assert_eq!(cut("abcdef", 4), "abc…");
    }
}
