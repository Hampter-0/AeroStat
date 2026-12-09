//! Notices for panel users, like a failed backup or a new version.

use super::*;

/// Email-only notices for people who run the panel. They never go to Discord,
/// since a channel is often public.
pub const ADMIN_EVENT_KINDS: [&str; 5] = [
    "admin_backup_failed",
    "admin_update_available",
    "admin_account_locked",
    "admin_users",
    "admin_security",
];

/// The permission someone needs to get an admin notice. None means super
/// users only, for changes to who can do everything.
pub fn admin_permission(kind: &str) -> Option<&'static str> {
    match kind {
        "admin_backup_failed" => Some("system.backups"),
        "admin_update_available" => Some("system.view"),
        "admin_account_locked" | "admin_users" => Some("users.view"),
        _ => None,
    }
}

pub struct AdminNotice {
    pub kind: &'static str,
    pub title: String,
    pub description: String,
    pub fields: Vec<(&'static str, String)>,
    /// A page in the panel, like "/manage/users".
    pub path: &'static str,
    /// Whoever caused it doesn't get an email about their own action.
    pub actor: Option<i64>,
}

/// Mails the notice, in the background, to everyone who turned it on and may
/// see it.
pub fn notify_admins(db: &PgPool, notice: AdminNotice) {
    let db = db.clone();
    tokio::spawn(async move {
        if mailer::config().is_none() {
            return;
        }
        if let Err(e) = deliver_admin(&db, notice).await {
            tracing::warn!("Could not send an admin email: {e}");
        }
    });
}

pub(super) fn admin_color(kind: &str) -> u32 {
    match kind {
        "admin_update_available" => BLUE,
        "admin_users" => GREY,
        _ => RED,
    }
}

pub(super) async fn deliver_admin(db: &PgPool, notice: AdminNotice) -> anyhow::Result<()> {
    let recipients: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT email FROM users
        WHERE email IS NOT NULL AND NOT suspended AND $1 = ANY(email_events) AND id IS DISTINCT FROM $3
          AND (user_is_super(id) OR ($2::text IS NOT NULL AND $2 = ANY(user_permissions(id))))
        "#,
    )
    .bind(notice.kind)
    .bind(admin_permission(notice.kind))
    .bind(notice.actor)
    .fetch_all(db)
    .await?;
    if recipients.is_empty() {
        return Ok(());
    }

    let settings = load(db).await?;
    let site = site_name(db).await;
    let color = admin_color(notice.kind);
    let content = Content {
        title: notice.title.chars().take(256).collect(),
        description: notice.description.chars().take(2000).collect(),
        color,
        url: link(&settings, notice.path),
        image: None,
        fields: notice
            .fields
            .into_iter()
            .map(|(name, value)| field(name, value, true))
            .collect(),
        email: notification_templates::EmailParts::default(),
    };
    let (_, text) = email_body(
        &site,
        &content,
        &settings,
        &crate::email_layout::brand(db).await,
        &Footer::PanelUser,
    );
    let text = text.replace("View on the status page", "Open the panel");
    let brand = crate::email_layout::brand(db).await;
    let mut body = crate::email_layout::heading(&content.title);
    body.push_str(&crate::email_layout::paragraph(&content.description));
    let fact_lines: Vec<String> = content
        .fields
        .iter()
        .map(|f| format!("{}: {}", f.name, f.value))
        .collect();
    if !fact_lines.is_empty() {
        body.push_str(&crate::email_layout::facts(&fact_lines));
    }
    if let Some(url) = &content.url {
        body.push_str(&brand.button(url, "Open the panel"));
    }
    let html = brand.page(&body);
    for (to,) in recipients {
        let email = mailer::Email {
            to: to.clone(),
            subject: format!("[{site}] {}", content.title),
            html: html.clone(),
            text: text.clone(),
            site_name: site.clone(),
            unsubscribe: None,
        };
        send_logged_email(db, notice.kind, &content.title, email).await;
    }
    Ok(())
}
