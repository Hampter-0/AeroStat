//! Test messages from the panel, logged like real ones.

use super::*;

pub(super) async fn test_record(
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

    let message = PushMessage::from_content(&site, &plain, is_urgent(event));
    for channel in &settings.push {
        let result = send_push(channel, &message).await;
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        test_record(
            db,
            channel.kind,
            &plain.title,
            channel.target(),
            json!(message),
            &result,
        )
        .await;
        if let Some(error) = failed {
            anyhow::bail!("{error}");
        }
        sent.push(kind_name(channel.kind));
    }

    if let (Some(to), Some(_), true) = (email, mailer::config(), settings.email_on()) {
        let (html, text) = email_body(
            &site,
            &plain,
            &settings,
            &crate::email_layout::brand(db).await,
            &Footer::PanelUser,
        );
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {}", plain.title),
            html,
            text,
            site_name: site.clone(),
            unsubscribe: None,
        };
        send_logged_email(db, "test", &plain.title, email).await;
        sent.push("email");
    }

    Ok(sent)
}

pub(super) async fn test_content(
    db: &PgPool,
    settings: &NotificationSettings,
    channel: &str,
) -> Content {
    Content {
        title: "Notifications are working".to_string(),
        description: format!(
            "This {channel} will get a message when a service goes down or comes back, and when an incident or maintenance is posted."
        ),
        color: GREEN,
        url: link(settings, "/"),
        image: card_image(db, settings, test_card(db).await).await,
        fields: Vec::new(),
        email: notification_templates::EmailParts::default(),
    }
}

/// The "Send test message" button: a sample to Discord, Slack and the
/// webhook, whichever are set. Stops at the first one that refuses.
pub async fn send_test_message(
    db: &PgPool,
    settings: &NotificationSettings,
) -> anyhow::Result<Vec<&'static str>> {
    let content = test_content(db, settings, "channel").await;
    send_test_content(db, settings, content).await
}

/// Sends a message to Discord, Slack and the webhook, whichever are set, and
/// logs each send as a test.
pub(super) async fn send_test_content(
    db: &PgPool,
    settings: &NotificationSettings,
    content: Content,
) -> anyhow::Result<Vec<&'static str>> {
    let site = site_name(db).await;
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
                discord_embed(&site, content.clone()),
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
    let message = PushMessage::from_content(&site, &content, false);
    for channel in &settings.push {
        let name = kind_name(channel.kind);
        let result = send_push(channel, &message).await;
        let failed = result.as_ref().err().map(|e| format!("{e:#}"));
        test_record(
            db,
            channel.kind,
            &title,
            channel.target(),
            json!(message),
            &result,
        )
        .await;
        if let Some(error) = failed {
            anyhow::bail!("{name} refused the message: {error}");
        }
        sent.push(name);
    }
    Ok(sent)
}

/// The test button in a push channel's dialog: one message to that channel as
/// saved, also while its switch is off.
pub async fn send_push_test(db: &PgPool, kind: &'static str) -> anyhow::Result<&'static str> {
    let settings = load_saved(db).await?;
    let Some(channel) = settings.push.iter().find(|channel| channel.kind == kind) else {
        anyhow::bail!("Save {} first", kind_name(kind));
    };
    let site = site_name(db).await;
    let mut content = test_content(db, &settings, "channel").await;
    content.image = None;
    let message = PushMessage::from_content(&site, &content, false);
    let result = send_push(channel, &message).await;
    test_record(
        db,
        kind,
        &message.title,
        channel.target(),
        json!(message),
        &result,
    )
    .await;
    result?;
    Ok(kind_name(kind))
}

/// Sends a template filled with sample values to every channel and by email
/// to the person who asked, so they see how it looks.
pub async fn send_template_test(
    db: &PgPool,
    email: Option<String>,
    id: &str,
    title: String,
    body: String,
    own_email: notification_templates::EmailParts,
) -> anyhow::Result<Vec<&'static str>> {
    let settings = load(db).await?;
    let color = match id {
        "service_down" | "group_down" => RED,
        "maintenance_started" => BLUE,
        "maintenance_cancelled" => GREY,
        "service_up"
        | "group_up"
        | "response_normal"
        | "incident_resolved"
        | "maintenance_completed" => GREEN,
        _ => YELLOW,
    };
    let content = Content {
        title: format!("Test: {title}").chars().take(256).collect(),
        description: body.chars().take(2000).collect(),
        color,
        url: link(&settings, "/"),
        image: None,
        fields: Vec::new(),
        email: own_email,
    };
    let mut sent = send_test_content(db, &settings, content.clone()).await?;
    if let (Some(to), Some(_), true) = (email, mailer::config(), settings.email_on()) {
        let site = site_name(db).await;
        let (html, text) = email_body(
            &site,
            &content,
            &settings,
            &crate::email_layout::brand(db).await,
            &Footer::PanelUser,
        );
        let subject = content
            .email
            .subject
            .as_ref()
            .map(|subject| format!("Test: {subject}"))
            .unwrap_or_else(|| content.title.clone());
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {subject}"),
            html,
            text,
            site_name: site.clone(),
            unsubscribe: None,
        };
        send_logged_email(db, "test", &content.title, email).await;
        sent.push("email");
    }
    Ok(sent)
}
