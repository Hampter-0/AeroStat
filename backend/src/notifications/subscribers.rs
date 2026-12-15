//! Emails to visitors who signed up on the status page. The team picks which
//! kinds they get: incidents and maintenance by default, and services going
//! down or coming back when that is turned on.

use super::*;

/// The services an event is about, or None when subscribers don't get it.
/// Reminders while something stays down are never sent to them.
async fn subscriber_services(db: &PgPool, event: &Event) -> Option<Vec<String>> {
    match event {
        Event::IncidentCreated { services, .. }
        | Event::IncidentUpdated { services, .. }
        | Event::MaintenanceScheduled { services, .. }
        | Event::MaintenanceStarted { services, .. }
        | Event::MaintenanceCompleted { services, .. }
        | Event::MaintenanceCancelled { services, .. } => Some(services.clone()),
        Event::ServiceDown {
            service_id, repeat, ..
        } => (!repeat).then(|| vec![service_id.clone()]),
        Event::ServiceUp { service_id, .. } => Some(vec![service_id.clone()]),
        Event::GroupDown { down, repeat, .. } => (!repeat).then(|| down.clone()),
        Event::GroupUp { group, .. } => sqlx::query_scalar(
            "SELECT s.id FROM services s JOIN groups g ON g.id = s.group_id WHERE g.name = $1",
        )
        .bind(group)
        .fetch_all(db)
        .await
        .ok(),
        _ => None,
    }
}

/// Down and up emails for the public: what is down and since when, without
/// the error, the check log or the team's own template.
async fn public_service_content(db: &PgPool, event: &Event, times: &Times, content: &mut Content) {
    let text = match event {
        Event::ServiceDown {
            service_id, since, ..
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            Some((
                format!("{name} is down"),
                format!(
                    "{name} stopped working at {}. Our automatic checks found this.",
                    times.format(*since)
                ),
            ))
        }
        Event::GroupDown {
            group, down, since, ..
        } => {
            let names = service_names(db, down).await;
            Some((
                format!("{group} is down"),
                format!(
                    "{} stopped working at {}. Our automatic checks found this.",
                    names.join(", "),
                    times.format(*since)
                ),
            ))
        }
        Event::ServiceUp {
            service_id,
            down_since,
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            Some((
                format!("{name} is back up"),
                format!(
                    "{name} works again. It was down for {}.",
                    duration_text(seconds)
                ),
            ))
        }
        Event::GroupUp { group, down_since } => {
            let seconds = (Utc::now() - *down_since).num_seconds().max(0);
            Some((
                format!("{group} is back up"),
                format!(
                    "Everything in {group} works again. It was down for {}.",
                    duration_text(seconds)
                ),
            ))
        }
        _ => None,
    };
    if let Some((title, description)) = text {
        content.title = title;
        content.description = description;
        content.fields.clear();
        content.email = notification_templates::EmailParts::default();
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
    if !crate::subscribers::events(db)
        .await
        .iter()
        .any(|kind| kind == event.kind())
    {
        return Ok(());
    }
    let Some(mut services) = subscriber_services(db, event).await else {
        return Ok(());
    };
    // Down and up of a service that isn't on the status page stay with the team.
    if matches!(
        event,
        Event::ServiceDown { .. }
            | Event::ServiceUp { .. }
            | Event::GroupDown { .. }
            | Event::GroupUp { .. }
    ) {
        services = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT s.id FROM services s WHERE s.id = ANY($1) AND {}",
            crate::subscribers::ON_PAGE
        )))
        .bind(&services)
        .fetch_all(db)
        .await?;
        if services.is_empty() {
            return Ok(());
        }
    }
    if !crate::subscribers::available(db).await {
        return Ok(());
    }
    let Some(base) = settings.public_url.clone() else {
        return Ok(());
    };
    let groups: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT COALESCE(group_id, $2) FROM services WHERE id = ANY($1)",
    )
    .bind(&services)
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
    let mut content = content(db, settings, event, &times, image).await;
    public_service_content(db, event, &times, &mut content).await;
    let brand = crate::email_layout::brand(db).await;
    let subject = content
        .email
        .subject
        .clone()
        .unwrap_or_else(|| content.title.clone());
    for (to, token) in recipients {
        let links = crate::subscribers::stop_links(&base, &token);
        let (html, text) = email_body(
            &site,
            &content,
            settings,
            &brand,
            &Footer::Subscriber {
                unsubscribe: links.page,
            },
        );
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {subject}"),
            html,
            text,
            site_name: site.clone(),
            unsubscribe: Some(links.one_click),
        };
        send_logged_email(db, event.kind(), &content.title, email).await;
    }
    Ok(())
}
