//! Emails to visitors who signed up on the status page. The team picks which
//! kinds they get: incidents and maintenance by default, and services going
//! down or coming back when that is turned on.

use super::*;
use crate::status_pages::Scope;

/// The event as subscribers of one page get it: only the services on that
/// page. None when it is not for them.
async fn page_event(db: &PgPool, scope: &Scope, event: &Event) -> anyhow::Result<Option<Event>> {
    let mut event = event.clone();
    match &mut event {
        Event::IncidentCreated { id, services, .. }
        | Event::IncidentUpdated { id, services, .. } => {
            if !shows(db, scope, "incidents", *id).await? {
                return Ok(None);
            }
            *services = scope.keep(db, services).await?;
        }
        Event::MaintenanceScheduled { id, services, .. }
        | Event::MaintenanceStarted { id, services, .. }
        | Event::MaintenanceCompleted { id, services, .. }
        | Event::MaintenanceCancelled { id, services, .. } => {
            if !shows(db, scope, "maintenance", *id).await? {
                return Ok(None);
            }
            *services = scope.keep(db, services).await?;
        }
        // Reminders while something stays down are never sent to them.
        Event::ServiceDown { repeat: true, .. } | Event::GroupDown { repeat: true, .. } => {
            return Ok(None);
        }
        Event::ServiceDown { service_id, .. } | Event::ServiceUp { service_id, .. } => {
            if scope
                .keep(db, std::slice::from_ref(service_id))
                .await?
                .is_empty()
            {
                return Ok(None);
            }
        }
        Event::GroupDown { down, .. } => {
            *down = scope.keep(db, down).await?;
            if down.is_empty() {
                return Ok(None);
            }
        }
        Event::GroupUp { group, .. } => {
            if scope
                .keep(db, &group_services(db, group).await?)
                .await?
                .is_empty()
            {
                return Ok(None);
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(event))
}

/// Whether an incident or maintenance shows on this page.
async fn shows(db: &PgPool, scope: &Scope, table: &str, id: i64) -> anyhow::Result<bool> {
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM {table} WHERE id = $1 AND {})",
        scope.event_sql(table)
    )))
    .bind(id)
    .fetch_one(db)
    .await?)
}

async fn group_services(db: &PgPool, group: &str) -> anyhow::Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT s.id FROM services s JOIN groups g ON g.id = s.group_id WHERE g.name = $1",
    )
    .bind(group)
    .fetch_all(db)
    .await?)
}

/// The services that decide which parts of the page the event is about.
async fn event_services(db: &PgPool, scope: &Scope, event: &Event) -> anyhow::Result<Vec<String>> {
    Ok(match event {
        Event::IncidentCreated { services, .. }
        | Event::IncidentUpdated { services, .. }
        | Event::MaintenanceScheduled { services, .. }
        | Event::MaintenanceStarted { services, .. }
        | Event::MaintenanceCompleted { services, .. }
        | Event::MaintenanceCancelled { services, .. } => services.clone(),
        Event::ServiceDown { service_id, .. } | Event::ServiceUp { service_id, .. } => {
            vec![service_id.clone()]
        }
        Event::GroupDown { down, .. } => down.clone(),
        Event::GroupUp { group, .. } => scope.keep(db, &group_services(db, group).await?).await?,
        _ => Vec::new(),
    })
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

/// Mails the subscribers of every status page the event shows on.
pub(super) async fn deliver(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
) -> anyhow::Result<()> {
    if !crate::subscribers::events(db)
        .await
        .iter()
        .any(|kind| kind == event.kind())
    {
        return Ok(());
    }
    for scope in Scope::all(db).await? {
        if let Err(e) = deliver_page(db, &scope, settings, event).await {
            let page = scope.site_name(db).await;
            tracing::warn!("Could not email the subscribers of {page}: {e}");
        }
    }
    Ok(())
}

/// Mails every confirmed subscriber who wants this part of the page. An event
/// without services is about everything, so everyone gets it.
async fn deliver_page(
    db: &PgPool,
    scope: &Scope,
    settings: &NotificationSettings,
    event: &Event,
) -> anyhow::Result<()> {
    if !crate::subscribers::available(db, scope).await {
        return Ok(());
    }
    let Some(base) = scope.address(db).await else {
        return Ok(());
    };
    let Some(event) = page_event(db, scope, event).await? else {
        return Ok(());
    };
    let event = &event;
    let services = event_services(db, scope, event).await?;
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
          AND page_id IS NOT DISTINCT FROM $2
          AND (group_ids IS NULL OR cardinality($1::text[]) = 0 OR group_ids && $1)
        ORDER BY id
        "#,
    )
    .bind(&groups)
    .bind(scope.page_id())
    .fetch_all(db)
    .await?;
    if recipients.is_empty() {
        return Ok(());
    }

    // Links and the picture go to this page, never to another one.
    let mut settings = settings.clone();
    settings.public_url = Some(base.clone());
    settings.page_name = scope.page().map(|page| page.name.clone());
    let settings = &settings;
    let image = card_image(db, settings, event_card(db, event).await).await;
    let site = scope.site_name(db).await;
    let times = Times::Email(site_settings::timezone(db).await);
    let mut content = content(db, settings, event, &times, image).await;
    public_service_content(db, event, &times, &mut content).await;
    let brand = crate::email_layout::page_brand(db, scope).await;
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
