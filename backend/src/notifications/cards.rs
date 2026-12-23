//! The picture at the top of a message, made by the frontend.

use super::*;

/// The picture shown with a message. The frontend draws it at /og/card/<id>.
pub(super) struct Card {
    pub(super) icon: &'static str,
    pub(super) color: &'static str,
    pub(super) headline: String,
    pub(super) subline: String,
}

/// Saves the card and returns its address. Stored once, so the picture keeps
/// showing what happened when the message was sent, not today's status.
pub(super) async fn card_image(
    db: &PgPool,
    settings: &NotificationSettings,
    card: Card,
) -> Option<String> {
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

/// The first line, and how many more there are.
fn card_line(lines: &[String]) -> String {
    match lines {
        [] => String::new(),
        [only] => only.trim_end_matches('.').to_string(),
        [first, rest @ ..] => format!("{}, and {} more", first.trim_end_matches('.'), rest.len()),
    }
}

pub(super) async fn event_card(db: &PgPool, event: &Event) -> Card {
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
                [only] => format!("{} ms, limit {} ms", only.ms, only.limit_ms),
                _ => format!(
                    "{} services, up to {} ms",
                    services.len(),
                    services.iter().map(|s| s.ms).max().unwrap_or(0)
                ),
            };
            Card {
                icon: "alert",
                color: "amber",
                headline: slow_headline(&labels),
                subline,
            }
        }
        Event::ServerLimit { service_id, lines } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            Card {
                icon: "alert",
                color: "amber",
                headline: format!("{name} needs attention"),
                subline: card_line(lines),
            }
        }
        Event::ServerNormal { service_id, lines } => {
            let name = service_names(db, std::slice::from_ref(service_id))
                .await
                .remove(0);
            Card {
                icon: "check",
                color: "green",
                headline: format!("{name} is within its limits again"),
                subline: card_line(lines),
            }
        }
        Event::ResponseNormal { services } => Card {
            icon: "check",
            color: "green",
            headline: "Performance back to normal".to_string(),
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

pub(super) async fn test_card(db: &PgPool) -> Card {
    Card {
        icon: "check",
        color: "green",
        headline: "Notifications are working".to_string(),
        subline: site_name(db).await,
    }
}
