//! Incident and maintenance emails to visitors who subscribed on the status
//! page. Checks themselves never mail subscribers: they only hear what the
//! team posts.

use super::*;

/// The services an incident or maintenance is about. None for events that
/// subscribers don't get.
fn subscriber_services(event: &Event) -> Option<&[String]> {
    match event {
        Event::IncidentCreated { services, .. }
        | Event::IncidentUpdated { services, .. }
        | Event::MaintenanceScheduled { services, .. }
        | Event::MaintenanceStarted { services, .. }
        | Event::MaintenanceCompleted { services, .. }
        | Event::MaintenanceCancelled { services, .. } => Some(services),
        _ => None,
    }
}

/// Mails every confirmed subscriber who wants this part of the page. An event
/// without services is about everything, so everyone gets it.
pub(super) async fn deliver(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    image: Option<String>,
) -> anyhow::Result<()> {
    let Some(services) = subscriber_services(event) else {
        return Ok(());
    };
    if !crate::subscribers::available(db).await {
        return Ok(());
    }
    let Some(base) = settings.public_url.clone() else {
        return Ok(());
    };
    let groups: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT COALESCE(group_id, $2) FROM services WHERE id = ANY($1)",
    )
    .bind(services)
    .bind(crate::subscribers::OTHER)
    .fetch_all(db)
    .await?;
    let recipients: Vec<(String, String)> = sqlx::query_as(
        r#"
        SELECT email, token FROM subscribers
        WHERE confirmed_at IS NOT NULL
          AND (group_ids IS NULL OR cardinality($1::text[]) = 0 OR group_ids && $1)
        ORDER BY id
        "#,
    )
    .bind(&groups)
    .fetch_all(db)
    .await?;
    if recipients.is_empty() {
        return Ok(());
    }

    let site = site_name(db).await;
    let times = Times::Email(site_settings::timezone(db).await);
    let content = content(db, settings, event, &times, image).await;
    let brand = crate::email_layout::brand(db).await;
    let subject = content
        .email
        .subject
        .clone()
        .unwrap_or_else(|| content.title.clone());
    let base = base.trim_end_matches('/').to_string();
    for (to, token) in recipients {
        let page = format!("{base}/unsubscribe?token={token}");
        let (html, text) = email_body(
            &site,
            &content,
            settings,
            &brand,
            &Footer::Subscriber {
                unsubscribe: page.clone(),
            },
        );
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {subject}"),
            html,
            text,
            site_name: site.clone(),
            unsubscribe: Some(format!("{base}/api/unsubscribe/{token}")),
        };
        send_logged_email(db, event.kind(), &content.title, email).await;
    }
    Ok(())
}
