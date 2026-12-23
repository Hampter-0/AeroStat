//! What a message says, before it is shaped for a channel.

use super::*;

/// "200 or 204" for the codes a service is expected to answer with.
pub(super) async fn expected_codes(db: &PgPool, service_id: &str) -> Option<String> {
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
pub(super) async fn down_reason(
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

pub(super) async fn content(
    db: &PgPool,
    settings: &NotificationSettings,
    event: &Event,
    times: &Times,
    image: Option<String>,
) -> Content {
    let mut fields: Vec<Field> = Vec::new();
    let mut vars: BTreeMap<String, String> = BTreeMap::new();
    let mut var = |name: &str, value: String| {
        vars.insert(name.to_string(), value);
    };

    let (title, description, color, url, services) = match event {
        Event::ServiceDown {
            service_id,
            status_code,
            error,
            since,
            ..
        } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let reason = down_reason(db, service_id, *status_code, error).await;
            if let Some(url) = link(settings, &format!("/manage/services/{service_id}")) {
                fields.push(field("Check log", url, false));
            }
            var("service", name.clone());
            var("reason", reason.clone());
            var("since", times.format(*since));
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
            var("service", name.clone());
            var("duration", duration_text(seconds));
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
            ..
        } => {
            let cause_name = service_names(db, std::slice::from_ref(cause))
                .await
                .remove(0);
            let reason = down_reason(db, cause, *status_code, error).await;
            let names = service_names(db, down).await;
            fields.push(field("Services down", names.join(", "), false));
            var("group", group.clone());
            var("service", cause_name.clone());
            var("reason", reason.clone());
            var("since", times.format(*since));
            var("services_down", names.join(", "));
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
            var("group", group.clone());
            var("duration", duration_text(seconds));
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
            var("service", name.clone());
            var("expires", times.format(*expires_at));
            var("days_left", left.clone());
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
                if services.len() == 1 {
                    lines.push(format!(
                        "Responds slowly: {} ms, limit {} ms.",
                        service.ms, service.limit_ms
                    ));
                } else {
                    lines.push(format!(
                        "{name} responds slowly: {} ms, limit {} ms.",
                        service.ms, service.limit_ms
                    ));
                }
            }
            if services.len() > 10 {
                lines.push(format!("And {} more.", services.len() - 10));
            }
            var("details", lines.join("\n"));
            (
                slow_headline(&affected_labels(db, &ids).await),
                lines.join("\n"),
                YELLOW,
                link(settings, "/"),
                ids,
            )
        }
        Event::ServerLimit { service_id, lines } | Event::ServerNormal { service_id, lines } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            let details = lines.join("\n");
            var("service", name.clone());
            var("details", details.clone());
            let (title, color) = if matches!(event, Event::ServerLimit { .. }) {
                (format!("{name} needs attention"), YELLOW)
            } else {
                (format!("{name} is within its limits again"), GREEN)
            };
            // The figures are only in the panel, not on the status page.
            (
                title,
                details,
                color,
                link(settings, &format!("/manage/services/{service_id}")),
                Vec::new(),
            )
        }
        Event::ResponseNormal { services } => (
            normal_headline(&affected_labels(db, services).await),
            "Response times are within the limit again.".to_string(),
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
            var("title", title.clone());
            var("status", capitalize(status));
            var("severity", capitalize(severity));
            var("message", message.clone());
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
            var("title", title.clone());
            var("status", capitalize(status));
            var("severity", capitalize(severity));
            var("message", message.clone());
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
        } => {
            var("title", title.clone());
            var("start", times.format(*start));
            var("end", times.format(*end));
            (
                format!("Maintenance planned: {title}"),
                format!("From {} to {}.", times.format(*start), times.format(*end)),
                YELLOW,
                link(settings, &format!("/maintenance/{id}")),
                services.clone(),
            )
        }
        Event::MaintenanceStarted {
            id,
            title,
            end,
            services,
        } => {
            var("title", title.clone());
            var("end", times.format(*end));
            (
                format!("Maintenance started: {title}"),
                format!("Planned to end at {}.", times.format(*end)),
                BLUE,
                link(settings, &format!("/maintenance/{id}")),
                services.clone(),
            )
        }
        Event::MaintenanceCompleted {
            id,
            title,
            services,
        } => {
            var("title", title.clone());
            (
                format!("Maintenance completed: {title}"),
                "Everything should work normally again.".to_string(),
                GREEN,
                link(settings, &format!("/maintenance/{id}")),
                services.clone(),
            )
        }
        Event::MaintenanceCancelled {
            id,
            title,
            message,
            services,
        } => {
            var("title", title.clone());
            var("message", message.clone());
            (
                format!("Maintenance cancelled: {title}"),
                message.clone(),
                GREY,
                link(settings, &format!("/maintenance/{id}")),
                services.clone(),
            )
        }
    };

    let names = affected_labels(db, &services).await;
    if !names.is_empty() {
        fields.push(field("Affected services", names.join(", "), false));
    }

    let site = match &settings.page_name {
        Some(name) => name.clone(),
        None => site_name(db).await,
    };
    vars.insert("site".to_string(), site);
    vars.insert("link".to_string(), url.clone().unwrap_or_default());
    vars.insert("affected".to_string(), names.join(", "));
    let email =
        notification_templates::email_parts(&settings.templates, event.template_id(), &vars);
    let (title, description) = notification_templates::apply(
        &settings.templates,
        event.template_id(),
        &vars,
        title,
        description,
    );

    Content {
        title: title.chars().take(256).collect(),
        description: description.chars().take(2000).collect(),
        color,
        url,
        image,
        fields,
        email,
    }
}
