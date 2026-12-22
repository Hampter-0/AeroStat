//! Email subscribers: visitors who get incident and maintenance updates. They
//! sign up on the status page, confirm with a link and can leave with the link
//! in every email.

use sqlx::PgPool;

use crate::mailer;
use crate::site_settings;
use crate::status_pages::Scope;

/// A confirm link works this long.
pub const CONFIRM_DAYS: i32 = 7;

/// The group key for services without a group.
pub const OTHER: &str = "other";

/// The kinds of updates subscribers can get. Certificates and slow responses
/// stay with the team.
pub const EVENTS: [&str; 9] = [
    "service_down",
    "service_up",
    "incident_created",
    "incident_updated",
    "incident_resolved",
    "maintenance_scheduled",
    "maintenance_started",
    "maintenance_completed",
    "maintenance_cancelled",
];

/// What subscribers get until it is changed: only what the team posts.
const DEFAULT_EVENTS: [&str; 7] = [
    "incident_created",
    "incident_updated",
    "incident_resolved",
    "maintenance_scheduled",
    "maintenance_started",
    "maintenance_completed",
    "maintenance_cancelled",
];

/// Stored when nothing is picked, because an empty value means the default.
const NO_EVENTS: &str = "none";

pub async fn events(db: &PgPool) -> Vec<String> {
    let stored = site_settings::all(db)
        .await
        .ok()
        .and_then(|mut values| values.remove(site_settings::SUBSCRIBE_EVENTS));
    match stored {
        None => DEFAULT_EVENTS.iter().map(|kind| kind.to_string()).collect(),
        Some(value) => parse_events(&value),
    }
}

fn parse_events(value: &str) -> Vec<String> {
    EVENTS
        .iter()
        .filter(|kind| value.split(',').any(|part| part.trim() == **kind))
        .map(|kind| kind.to_string())
        .collect()
}

/// The value to store for these picks.
pub fn events_value(picked: &[String]) -> String {
    let known: Vec<&str> = EVENTS
        .iter()
        .copied()
        .filter(|kind| picked.iter().any(|pick| pick == kind))
        .collect();
    if known.is_empty() {
        NO_EVENTS.to_string()
    } else {
        known.join(",")
    }
}

/// The links to stop the emails: the page a person opens, and the address the
/// one-click Unsubscribe button in mail apps posts to.
pub struct StopLinks {
    pub page: String,
    pub one_click: String,
}

pub fn stop_links(base: &str, token: &str) -> StopLinks {
    let base = base.trim_end_matches('/');
    StopLinks {
        page: format!("{base}/unsubscribe?token={token}"),
        one_click: format!("{base}/api/unsubscribe/{token}"),
    }
}

/// The stop line as a small paragraph at the bottom of an email.
pub fn stop_paragraph(html: &str) -> String {
    format!(
        r#"<p class="sub" style="margin:16px 0 0;font-size:12px;line-height:1.5;color:#64748b">{html}</p>"#
    )
}

/// The line at the bottom of every email to a subscriber, as HTML and as text.
pub fn stop_footer(site: &str, page: &str) -> (String, String) {
    let html = format!(
        r#"You get this email because you signed up for updates from {}. <a href="{}" style="color:#64748b">Stop these emails</a>"#,
        crate::email_layout::escape(site),
        crate::email_layout::escape(page)
    );
    let text = format!(
        "You get this email because you signed up for updates from {site}.\nStop these emails: {page}"
    );
    (html, text)
}

/// Subscribing is turned on, mail is set up and the status page address is
/// known, so the links in the emails work.
pub async fn available(db: &PgPool, scope: &Scope) -> bool {
    turned_on(db, scope).await
        && mailer::config().is_some()
        && scope.address(db).await.is_some()
        && !crate::page_access::is_private(db, scope).await
}

pub async fn turned_on(db: &PgPool, scope: &Scope) -> bool {
    if let Some(page) = scope.page() {
        return page.subscribe_email;
    }
    site_settings::all(db)
        .await
        .ok()
        .and_then(|mut values| values.remove(site_settings::SUBSCRIBE_EMAIL))
        .is_some_and(|value| value == "true")
}

#[derive(serde::Serialize, Clone)]
pub struct Choice {
    pub id: String,
    pub name: String,
}

/// SQL for a service `s` that shows on the main status page: neither it nor its
/// group is hidden.
pub const ON_PAGE: &str = "(s.show_on_page AND (s.group_id IS NULL OR EXISTS (SELECT 1 FROM groups hidden_check WHERE hidden_check.id = s.group_id AND hidden_check.show_on_page)))";

/// What people can pick: every group with services on the status page, and
/// Other when some of those have no group.
pub async fn choices(db: &PgPool, scope: &Scope) -> anyhow::Result<Vec<Choice>> {
    let on_page = scope.service_sql();
    let groups: Vec<(String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT g.id, g.name FROM groups g WHERE EXISTS (SELECT 1 FROM services s WHERE s.group_id = g.id AND {on_page}) ORDER BY g.sort_order, g.name"
    )))
    .fetch_all(db)
    .await?;
    let mut list: Vec<Choice> = groups
        .into_iter()
        .map(|(id, name)| Choice { id, name })
        .collect();
    let (ungrouped,): (bool,) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM services s WHERE s.group_id IS NULL AND {on_page})"
    )))
    .fetch_one(db)
    .await?;
    if ungrouped {
        list.push(Choice {
            id: OTHER.to_string(),
            name: other_label(!list.is_empty()),
        });
    }
    Ok(list)
}

/// "Other services" next to groups, "All services" when nothing has a group.
fn other_label(has_groups: bool) -> String {
    if has_groups {
        "Other services".to_string()
    } else {
        "All services".to_string()
    }
}

/// The names of picked groups, in the order of the status page. None means
/// everything.
pub fn labels(picked: &Option<Vec<String>>, choices: &[Choice]) -> Option<Vec<String>> {
    picked.as_ref().map(|ids| {
        choices
            .iter()
            .filter(|choice| ids.contains(&choice.id))
            .map(|choice| choice.name.clone())
            .collect()
    })
}

/// Removes subscriptions that were never confirmed.
pub async fn cleanup(db: &PgPool) -> anyhow::Result<u64> {
    let result = sqlx::query(
        "DELETE FROM subscribers WHERE confirmed_at IS NULL AND created_at < now() - make_interval(days => $1)",
    )
    .bind(CONFIRM_DAYS)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes[..]);
    hex::encode(bytes)
}

/// Tokens are 64 hex characters, anything else is refused before the database.
pub fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str, name: &str) -> Choice {
        Choice {
            id: id.to_string(),
            name: name.to_string(),
        }
    }

    #[test]
    fn labels_follow_the_page_order() {
        let choices = vec![
            choice("web", "Websites"),
            choice("api", "APIs"),
            choice(OTHER, "Other services"),
        ];
        let picked = Some(vec![
            "other".to_string(),
            "web".to_string(),
            "gone".to_string(),
        ]);
        assert_eq!(
            labels(&picked, &choices),
            Some(vec!["Websites".to_string(), "Other services".to_string()])
        );
        assert_eq!(labels(&None, &choices), None);
    }

    #[test]
    fn tokens_are_checked() {
        assert!(valid_token(&new_token()));
        assert!(!valid_token("abc"));
        assert!(!valid_token(&"z".repeat(64)));
    }

    #[test]
    fn events_round_trip() {
        let picked = vec![
            "service_down".to_string(),
            "bogus".to_string(),
            "incident_created".to_string(),
        ];
        let value = events_value(&picked);
        assert_eq!(value, "service_down,incident_created");
        assert_eq!(
            parse_events(&value),
            vec!["service_down", "incident_created"]
        );
        assert_eq!(events_value(&[]), "none");
        assert!(parse_events("none").is_empty());
    }
}
