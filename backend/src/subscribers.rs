//! Email subscribers: visitors who get incident and maintenance updates. They
//! sign up on the status page, confirm with a link and can leave with the link
//! in every email.

use sqlx::PgPool;

use crate::mailer;
use crate::site_settings;

/// A confirm link works this long.
pub const CONFIRM_DAYS: i32 = 7;

/// The group key for services without a group.
pub const OTHER: &str = "other";

/// Subscribing is turned on, mail is set up and the status page address is
/// known, so the links in the emails work.
pub async fn available(db: &PgPool) -> bool {
    turned_on(db).await
        && mailer::config().is_some()
        && site_settings::public_url(db).await.is_some()
}

pub async fn turned_on(db: &PgPool) -> bool {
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

/// What people can pick: every group with services, and Other when some
/// services have no group.
pub async fn choices(db: &PgPool) -> anyhow::Result<Vec<Choice>> {
    let groups: Vec<(String, String)> = sqlx::query_as(
        "SELECT g.id, g.name FROM groups g WHERE EXISTS (SELECT 1 FROM services s WHERE s.group_id = g.id) ORDER BY g.sort_order, g.name",
    )
    .fetch_all(db)
    .await?;
    let mut list: Vec<Choice> = groups
        .into_iter()
        .map(|(id, name)| Choice { id, name })
        .collect();
    let (ungrouped,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM services WHERE group_id IS NULL)")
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
}
