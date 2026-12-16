//! Emails a user when something about their sign-in changes, so a stranger
//! with their password can't quietly change the account.

use sqlx::PgPool;

use crate::mailer;
use crate::site_settings;

pub enum Change {
    AppOn,
    AppOff,
    EmailCodesOn,
    EmailCodesOff,
    RecoveryCodes,
    PasswordChanged,
    PasswordReset,
    /// Sent to the old address, which no longer gets the account's mail.
    EmailChanged {
        new_address: Option<String>,
    },
    PasskeyAdded {
        name: String,
    },
    PasskeyRemoved {
        name: String,
    },
    PasswordLoginOn,
    PasswordLoginOff,
    TwoFactorResetBy {
        admin: String,
    },
    /// A sign-in from an IP address this account hasn't signed in from lately.
    NewSignIn {
        device: String,
    },
    /// Someone else changed this account in the panel.
    ChangedBy {
        admin: String,
        what: &'static str,
    },
}

impl Change {
    fn subject(&self) -> String {
        if let Change::ChangedBy { what, .. } = self {
            return format!("Your {what} was changed");
        }
        let text = match self {
            Change::AppOn => "Authenticator app turned on",
            Change::AppOff => "Authenticator app turned off",
            Change::EmailCodesOn => "Email codes turned on",
            Change::EmailCodesOff => "Email codes turned off",
            Change::RecoveryCodes => "New recovery codes made",
            Change::PasswordChanged => "Your password was changed",
            Change::PasswordReset => "Your password was reset",
            Change::EmailChanged { .. } => "Your email address was changed",
            Change::PasskeyAdded { .. } => "A passkey was added",
            Change::PasskeyRemoved { .. } => "A passkey was removed",
            Change::PasswordLoginOn => "Password sign-in turned on",
            Change::PasswordLoginOff => "Password sign-in turned off",
            Change::TwoFactorResetBy { .. } => "Your two-factor sign-in was reset",
            Change::NewSignIn { .. } => "New sign-in to your account",
            Change::ChangedBy { .. } => "Your account was changed",
        };
        text.to_string()
    }

    fn sentence(&self, site: &str) -> String {
        match self {
            Change::AppOn => format!("The authenticator app was turned on for your {site} account."),
            Change::AppOff => format!("The authenticator app was turned off for your {site} account."),
            Change::EmailCodesOn => format!("Sign-in codes by email were turned on for your {site} account."),
            Change::EmailCodesOff => format!("Sign-in codes by email were turned off for your {site} account."),
            Change::RecoveryCodes => {
                format!("New recovery codes were made for your {site} account. The old ones no longer work.")
            }
            Change::PasswordChanged => {
                format!("The password of your {site} account was changed. Your other sessions were signed out.")
            }
            Change::PasswordReset => {
                format!("The password of your {site} account was reset with a link sent to this address.")
            }
            Change::EmailChanged { new_address: Some(address) } => format!(
                "The email address of your {site} account was changed to {}. This address no longer gets its mail.",
                hint(address)
            ),
            Change::EmailChanged { new_address: None } => format!(
                "The email address was removed from your {site} account. This address no longer gets its mail."
            ),
            Change::PasskeyAdded { name } => format!("A passkey called \"{name}\" was added to your {site} account."),
            Change::PasskeyRemoved { name } => {
                format!("The passkey called \"{name}\" was removed from your {site} account.")
            }
            Change::PasswordLoginOn => format!("Signing in with a password was turned on for your {site} account."),
            Change::PasswordLoginOff => format!(
                "Signing in with a password was turned off for your {site} account. Only passkeys work now."
            ),
            Change::ChangedBy { admin, what } => {
                format!("{admin} changed the {what} of your {site} account in the panel.")
            }
            Change::NewSignIn { device } => {
                format!("Someone signed in to your {site} account from a new place, with {device}. If this was you, there is no need to do anything.")
            }
            Change::TwoFactorResetBy { admin } => format!(
                "{admin} reset the two-factor sign-in of your {site} account. You sign in with just your password until you set it up again."
            ),
        }
    }
}

/// "Chrome on Windows" from a user agent, for the new sign-in email.
pub fn device_text(user_agent: &str) -> String {
    let browser = if user_agent.contains("Edg/") {
        "Edge"
    } else if user_agent.contains("OPR/") {
        "Opera"
    } else if user_agent.contains("Firefox/") {
        "Firefox"
    } else if user_agent.contains("Chrome/") {
        "Chrome"
    } else if user_agent.contains("Safari/") {
        "Safari"
    } else {
        "a browser"
    };
    let system = if user_agent.contains("Windows") {
        "Windows"
    } else if user_agent.contains("iPhone") || user_agent.contains("iPad") {
        "iOS"
    } else if user_agent.contains("Mac OS") {
        "macOS"
    } else if user_agent.contains("Android") {
        "Android"
    } else if user_agent.contains("Linux") {
        "Linux"
    } else {
        ""
    };
    if system.is_empty() {
        browser.to_string()
    } else {
        format!("{browser} on {system}")
    }
}

/// Shows enough of an address to recognise it without giving it away.
fn hint(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}…@{domain}")
        }
        None => "another address".to_string(),
    }
}

/// Sends the email in the background. It goes to the user's address, or to
/// `to` when given (the old address after an email change). Nothing is sent
/// when email isn't set up or there is no address; failures are only logged.
pub fn notify(db: &PgPool, user_id: i64, change: Change, ip: Option<String>, to: Option<String>) {
    if mailer::config().is_none() {
        return;
    }
    let db = db.clone();
    tokio::spawn(async move {
        if let Err(e) = send(&db, user_id, change, ip, to).await {
            tracing::warn!("Could not send the security email to user {user_id}: {e:#}");
        }
    });
}

async fn send(
    db: &PgPool,
    user_id: i64,
    change: Change,
    ip: Option<String>,
    to: Option<String>,
) -> anyhow::Result<()> {
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT username, email FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    let Some((username, email)) = row else {
        return Ok(());
    };
    let Some(address) = to.or(email) else {
        return Ok(());
    };
    let id = if matches!(change, Change::NewSignIn { .. }) {
        "new_sign_in"
    } else {
        "account_changed"
    };
    if !crate::notification_templates::account_enabled(db, id).await {
        return Ok(());
    }

    let settings = site_settings::all(db).await.unwrap_or_default();
    let site = settings
        .get(site_settings::SITE_NAME)
        .cloned()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| site_settings::DEFAULT_SITE_NAME.to_string());
    let timezone = site_settings::timezone(db).await;
    let when = chrono::Utc::now()
        .with_timezone(&timezone)
        .format("%-d %b %Y, %H:%M %Z")
        .to_string();
    let profile = site_settings::public_url(db)
        .await
        .map(|url| format!("{}/manage/profile", url.trim_end_matches('/')));

    let mut vars = std::collections::BTreeMap::new();
    vars.insert("username".to_string(), username.clone());
    vars.insert("when".to_string(), when.clone());
    vars.insert("ip".to_string(), ip.clone().unwrap_or_default());
    vars.insert("profile".to_string(), profile.clone().unwrap_or_default());
    if let Change::NewSignIn { device } = &change {
        vars.insert("device".to_string(), device.clone());
    } else {
        vars.insert("change".to_string(), change.subject());
        vars.insert("details".to_string(), change.sentence(&site));
    }
    let mail = crate::notification_templates::account_email(db, id, vars, &site).await;

    let text = mail.text;
    let brand = crate::email_layout::brand(db).await;
    let html = brand.page(&brand.content(&mail.html));

    mailer::send(mailer::Email {
        to: address,
        subject: format!("[{site}] {}", mail.subject),
        html,
        text,
        site_name: site,
        unsubscribe: None,
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::device_text;

    #[test]
    fn names_browser_and_system() {
        let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
        assert_eq!(device_text(chrome), "Chrome on Windows");
        let safari = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
        assert_eq!(device_text(safari), "Safari on iOS");
        let edge =
            "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/131.0 Safari/537.36 Edg/131.0";
        assert_eq!(device_text(edge), "Edge on Windows");
        assert_eq!(device_text("curl/8.0"), "a browser");
    }
}
