//! Notification emails: who gets them and how they look.

use super::*;

/// Mails every panel user who turned this event on and is allowed to see it.
/// Each person gets their own email, so addresses are never shared.
pub(super) async fn deliver_email(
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
    let (html, text) = email_body(
        &site,
        &content,
        settings,
        &crate::email_layout::brand(db).await,
    );
    let subject = content
        .email
        .subject
        .clone()
        .unwrap_or_else(|| content.title.clone());
    for (to,) in recipients {
        let email = mailer::Email {
            to: to.clone(),
            subject: format!("[{site}] {subject}"),
            html: html.clone(),
            text: text.clone(),
            site_name: site.clone(),
        };
        send_logged_email(db, event.kind(), &content.title, email).await;
    }
    Ok(())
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

/// A sample email for the "Send test email" button.
pub async fn test_email(db: &PgPool, to: String) -> anyhow::Result<mailer::Email> {
    let settings = load(db).await?;
    let site = site_name(db).await;
    let content = test_content(db, &settings, "address").await;
    let (html, text) = email_body(
        &site,
        &content,
        &settings,
        &crate::email_layout::brand(db).await,
    );
    Ok(mailer::Email {
        to,
        subject: format!("[{site}] {}", content.title),
        html,
        text,
        site_name: site,
    })
}

/// A plain HTML email that also reads well in clients that block images.
pub(super) fn email_body(
    site: &str,
    content: &Content,
    settings: &NotificationSettings,
    brand: &crate::email_layout::Brand,
) -> (String, String) {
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
        image_row = format!(
            r#"<div style="margin:0 0 20px;border:1px solid #e2e8f0;border-radius:8px;overflow:hidden">{linked}</div>"#
        );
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
        button = brand.button(url, "View on the status page");
    }

    let mut manage = String::new();
    if let Some(url) = link(settings, "/manage/profile") {
        manage = format!(
            r#" <a href="{}" style="color:#64748b">Change your notifications</a>"#,
            escape(&url)
        );
    }

    let intro = match &content.email.html {
        Some(own) => brand.content(own),
        None => format!(
            r#"<h1 style="margin:0 0 12px;font-size:20px;line-height:1.3;color:#0f172a">{title}</h1>
<p style="margin:0 0 24px;font-size:15px;line-height:1.6;color:#334155">{description}</p>"#
        ),
    };
    let html = brand.page(&format!(
        r#"<div style="height:4px;margin:0 0 20px;border-radius:2px;background:{color};font-size:0;line-height:0">&nbsp;</div>
{image_row}{intro}
{fields_html}{button}
<p style="margin:16px 0 0;font-size:12px;line-height:1.5;color:#64748b">You get this email because you turned on email notifications on {site_html}.{manage}</p>"#,
        site_html = escape(site),
    ));

    let mut text = match &content.email.text {
        Some(own) => format!("{own}\n"),
        None => format!("{}\n\n{}\n", content.title, content.description),
    };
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
