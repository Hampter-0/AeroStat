use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::activity;
use crate::auth::CurrentUser;
use crate::email_layout;
use crate::error::ApiError;
use crate::mailer;
use crate::notifications::{self, ADMIN_EVENT_KINDS, EVENT_KINDS};
use crate::state::AppState;

#[derive(Serialize)]
pub struct EmailView {
    configured: bool,
    /// Where the settings come from: "panel", "env" or "none".
    source: &'static str,
    /// Mail is turned off under Settings → Email.
    disabled: bool,
    /// The environment has SMTP settings to fall back on.
    env_configured: bool,
    host: Option<String>,
    port: Option<u16>,
    encryption: Option<&'static str>,
    username: Option<String>,
    /// Only whether it is set. The password itself never leaves the server.
    password_set: bool,
    from_address: Option<String>,
    from_name: Option<String>,
    recipients: i64,
}

#[derive(Deserialize)]
pub struct TestBody {
    to: String,
}

/// The SMTP settings in use, for admins only. Never the password.
pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<EmailView>, ApiError> {
    user.require("system.email")?;
    let (recipients,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE email IS NOT NULL AND cardinality(email_events) > 0",
    )
    .fetch_one(&state.db)
    .await?;
    let (config, source, disabled) = mailer::current();
    let env_configured = mailer::env_configured();
    let view = match config {
        Some(config) => EmailView {
            configured: true,
            source: source.label(),
            disabled,
            env_configured,
            host: Some(config.host.clone()),
            port: Some(config.port),
            encryption: Some(config.encryption.label()),
            username: config.username.clone(),
            password_set: config.password_set(),
            from_address: Some(config.from_address.to_string()),
            from_name: config.from_name.clone(),
            recipients,
        },
        None => EmailView {
            configured: false,
            source: source.label(),
            disabled,
            env_configured,
            host: None,
            port: None,
            encryption: None,
            username: None,
            password_set: false,
            from_address: None,
            from_name: None,
            recipients,
        },
    };
    Ok(Json(view))
}

/// Sends a sample email right away and returns the mail server's error if it fails.
pub async fn test(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<TestBody>,
) -> Result<StatusCode, ApiError> {
    user.require("system.email")?;
    if mailer::config().is_none() {
        return Err(ApiError::BadRequest(
            "Email is not set up or turned off. Fill in the mail settings first".into(),
        ));
    }
    let to = body.to.trim().to_string();
    if !mailer::is_valid_address(&to) {
        return Err(ApiError::BadRequest("Enter a valid email address".into()));
    }
    let email = notifications::test_email(&state.db, to.clone()).await?;
    mailer::send(email)
        .await
        .map_err(|e| ApiError::BadRequest(format!("The mail server refused the email: {e}")))?;
    activity::record(
        &state.db,
        &user,
        "system",
        "sent a test email",
        None,
        "",
        Some(json!({ "to": to })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct MyNotifications {
    email: Option<String>,
    email_configured: bool,
    events: Vec<String>,
    /// Only the events this user is allowed to see.
    available_events: Vec<&'static str>,
}

#[derive(Deserialize)]
pub struct MyNotificationsBody {
    events: Vec<String>,
}

/// Keeps known kinds the user may see, once each.
fn clean_kinds(kinds: Vec<String>, allowed: &[&'static str]) -> Result<Vec<String>, ApiError> {
    let mut cleaned: Vec<String> = Vec::new();
    for kind in kinds {
        if !allowed.contains(&kind.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "Unknown notification: {kind}"
            )));
        }
        if !cleaned.contains(&kind) {
            cleaned.push(kind);
        }
    }
    Ok(cleaned)
}

fn available(user: &CurrentUser) -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = EVENT_KINDS
        .iter()
        .copied()
        .filter(|kind| user.require(notifications::permission_for(kind)).is_ok())
        .collect();
    for kind in ADMIN_EVENT_KINDS {
        let allowed = match notifications::admin_permission(kind) {
            Some(permission) => user.has(permission),
            None => user.is_admin,
        };
        if allowed {
            kinds.push(kind);
        }
    }
    kinds
}

pub async fn my_notifications(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<MyNotifications>, ApiError> {
    let (events,): (Vec<String>,) = sqlx::query_as("SELECT email_events FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    let allowed = available(&user);
    Ok(Json(MyNotifications {
        email: user.email.clone(),
        email_configured: mailer::config().is_some(),
        events: events
            .into_iter()
            .filter(|kind| allowed.contains(&kind.as_str()))
            .collect(),
        available_events: allowed,
    }))
}

pub async fn update_my_notifications(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<MyNotificationsBody>,
) -> Result<StatusCode, ApiError> {
    let allowed = available(&user);
    let events = clean_kinds(body.events, &allowed)?;
    sqlx::query("UPDATE users SET email_events = $1 WHERE id = $2")
        .bind(&events)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    activity::record(
        &state.db,
        &user,
        "account",
        "changed their notifications",
        None,
        "",
        Some(json!({ "events": events })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct LayoutView {
    header: String,
    footer: String,
    css: String,
    default_header: &'static str,
    default_footer: &'static str,
    default_css: &'static str,
    custom: bool,
}

#[derive(Deserialize)]
pub struct LayoutBody {
    header: String,
    footer: String,
    css: String,
}

/// The header, footer and CSS around every email. Fields show the code that
/// is used, the default when nothing is saved.
pub async fn layout(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<LayoutView>, ApiError> {
    user.require("system.email")?;
    let settings = crate::site_settings::all(&state.db).await?;
    let saved = |key: &str| settings.get(key).cloned().unwrap_or_default();
    let pick = |key: &str, default: &str| {
        let text = saved(key);
        if text.trim().is_empty() {
            default.to_string()
        } else {
            text
        }
    };
    Ok(Json(LayoutView {
        header: pick(email_layout::HEADER_KEY, email_layout::DEFAULT_HEADER),
        footer: pick(email_layout::FOOTER_KEY, email_layout::DEFAULT_FOOTER),
        css: pick(email_layout::CSS_KEY, email_layout::DEFAULT_CSS),
        default_header: email_layout::DEFAULT_HEADER,
        default_footer: email_layout::DEFAULT_FOOTER,
        default_css: email_layout::DEFAULT_CSS,
        custom: [
            email_layout::HEADER_KEY,
            email_layout::FOOTER_KEY,
            email_layout::CSS_KEY,
        ]
        .iter()
        .any(|key| !saved(key).trim().is_empty()),
    }))
}

fn check_layout(body: &LayoutBody) -> Result<(), ApiError> {
    for (name, text) in [
        ("header", &body.header),
        ("footer", &body.footer),
        ("CSS", &body.css),
    ] {
        if text.len() > email_layout::LAYOUT_MAX {
            return Err(ApiError::BadRequest(format!(
                "The {name} can be at most 100 KB"
            )));
        }
    }
    email_layout::check(&body.header)
        .map_err(|e| ApiError::BadRequest(format!("The header: {e}")))?;
    email_layout::check(&body.footer)
        .map_err(|e| ApiError::BadRequest(format!("The footer: {e}")))?;
    Ok(())
}

/// Saves the layout. Code that is the same as the default isn't stored.
pub async fn save_layout(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<LayoutBody>,
) -> Result<StatusCode, ApiError> {
    user.require("system.email")?;
    check_layout(&body)?;
    let parts = [
        (
            email_layout::HEADER_KEY,
            &body.header,
            email_layout::DEFAULT_HEADER,
        ),
        (
            email_layout::FOOTER_KEY,
            &body.footer,
            email_layout::DEFAULT_FOOTER,
        ),
        (email_layout::CSS_KEY, &body.css, email_layout::DEFAULT_CSS),
    ];
    let mut tx = state.db.begin().await?;
    for (key, text, default) in parts {
        let keep = if text.trim().is_empty() || text.trim() == default.trim() {
            ""
        } else {
            text.as_str()
        };
        crate::site_settings::store(&mut *tx, key, keep).await?;
    }
    tx.commit().await?;
    activity::record(
        &state.db,
        &user,
        "system",
        "changed the email layout",
        None,
        "email layout",
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct LayoutPreview {
    html: String,
}

/// A sample email with the given layout, for the preview in the panel.
pub async fn preview_layout(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<LayoutBody>,
) -> Result<Json<LayoutPreview>, ApiError> {
    user.require("system.email")?;
    check_layout(&body)?;
    let brand = email_layout::brand(&state.db)
        .await
        .for_preview()
        .with_layout(email_layout::Layout {
            header: body.header,
            footer: body.footer,
            css: body.css,
        });
    let mut sample = String::from(
        "<h1>New sign-in detected</h1><p>Someone signed in to your account from a new place.</p><ul><li>IP address: 203.0.113.9</li><li>Device: Firefox on Windows</li></ul><h2>If this wasn't you</h2><p>Change your password right away on <a href=\"#\">your profile</a>.</p>",
    );
    sample.push_str(&brand.button("#", "Open your profile"));
    let html = brand.try_page(&sample).map_err(ApiError::BadRequest)?;
    Ok(Json(LayoutPreview { html }))
}

#[derive(Deserialize)]
pub struct SettingsBody {
    disabled: bool,
    host: String,
    port: String,
    encryption: String,
    username: String,
    /// Missing keeps the saved password, an empty string removes it.
    password: Option<String>,
    from_address: String,
    from_name: String,
}

/// Saves the mail settings. An empty host removes them, so the settings in
/// .env apply again.
pub async fn save_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<SettingsBody>,
) -> Result<StatusCode, ApiError> {
    user.require("system.email")?;
    let host = body.host.trim().to_string();
    let port = body.port.trim().to_string();
    let encryption = body.encryption.trim().to_lowercase();
    let username = body.username.trim().to_string();
    let from_address = body.from_address.trim().to_string();
    let from_name = body.from_name.trim().to_string();
    if !host.is_empty() {
        if host.len() > 253 || host.contains(char::is_whitespace) {
            return Err(ApiError::BadRequest("Enter a valid mail host".into()));
        }
        if !port.is_empty() && port.parse::<u16>().map(|p| p == 0).unwrap_or(true) {
            return Err(ApiError::BadRequest(
                "The port must be a number from 1 to 65535".into(),
            ));
        }
        mailer::parse_encryption(Some(&encryption))
            .map_err(|e| ApiError::BadRequest(format!("{e}")))?;
        let sender = if from_address.is_empty() {
            username.clone()
        } else {
            from_address.clone()
        };
        if !mailer::is_valid_address(&sender) {
            return Err(ApiError::BadRequest(
                "Enter the address emails are sent from".into(),
            ));
        }
    }
    if username.len() > 254 || from_name.len() > 100 {
        return Err(ApiError::BadRequest(
            "The username or from name is too long".into(),
        ));
    }

    let mut tx = state.db.begin().await?;
    let set = |key: &'static str, value: String| (key, value);
    let mut values = vec![
        set(mailer::DISABLED, body.disabled.to_string()),
        set(mailer::HOST, host.clone()),
        set(mailer::PORT, port),
        set(mailer::ENCRYPTION, encryption),
        set(mailer::USERNAME, username),
        set(mailer::FROM_ADDRESS, from_address),
        set(mailer::FROM_NAME, from_name),
    ];
    if host.is_empty() {
        values.push(set(mailer::PASSWORD, String::new()));
    } else if body.password.is_none() && !has_saved_password(&state).await {
        // Moving from .env to the panel: keep using the password from .env.
        if let Some(password) = mailer::env_password() {
            let sealed = crate::two_factor::encrypt(password.as_bytes())
                .map_err(|e| ApiError::BadRequest(format!("{e}")))?;
            values.push(set(mailer::PASSWORD, sealed));
        }
    } else if let Some(password) = &body.password {
        if password.len() > 500 {
            return Err(ApiError::BadRequest("The password is too long".into()));
        }
        let sealed = if password.is_empty() {
            String::new()
        } else {
            crate::two_factor::encrypt(password.as_bytes())
                .map_err(|e| ApiError::BadRequest(format!("{e}")))?
        };
        values.push(set(mailer::PASSWORD, sealed));
    }
    for (key, value) in values {
        let empty = value.is_empty() || (key == mailer::DISABLED && value == "false");
        let keep = if empty || (host.is_empty() && key != mailer::DISABLED) {
            ""
        } else {
            value.as_str()
        };
        crate::site_settings::store(&mut *tx, key, keep).await?;
    }
    tx.commit().await?;
    mailer::reload(&state.db).await;
    activity::record(
        &state.db,
        &user,
        "system",
        "changed the email settings",
        None,
        "email settings",
        Some(json!({ "disabled": body.disabled, "host": host, "password": body.password.as_ref().map(|p| if p.is_empty() { "removed" } else { "changed" }).unwrap_or("unchanged") })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn has_saved_password(state: &AppState) -> bool {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = $1")
        .bind(mailer::PASSWORD)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .map(|value| !value.is_empty())
        .unwrap_or(false)
}
