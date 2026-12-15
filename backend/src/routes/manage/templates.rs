//! Message templates: the list, saving one, the preview and test sends.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::notifications::TestSent;
use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::mailer;
use crate::notification_templates;
use crate::notifications;
use crate::state::AppState;

const PERMISSION: &str = "settings";

#[derive(Serialize)]
pub struct TemplateVar {
    name: &'static str,
    hint: &'static str,
}

#[derive(Serialize)]
pub struct TemplateView {
    id: &'static str,
    label: &'static str,
    /// An account email (password reset, sign-in code) instead of a notification.
    account: bool,
    enabled: bool,
    can_disable: bool,
    /// Whether anything differs from the built-in template.
    custom: bool,
    default_title: &'static str,
    default_body: &'static str,
    default_email_subject: &'static str,
    default_email_body: String,
    vars: Vec<TemplateVar>,
    title: String,
    body: String,
    email_subject: String,
    email_body: String,
}

#[derive(Serialize)]
pub struct TemplatesView {
    templates: Vec<TemplateView>,
}

fn vars(list: &[(&'static str, &'static str, &'static str)]) -> Vec<TemplateVar> {
    list.iter()
        .map(|(name, hint, _)| TemplateVar { name, hint })
        .collect()
}

fn saved_text(saved: &serde_json::Value, id: &str, key: &str) -> String {
    saved
        .get(id)
        .and_then(|entry| entry.get(key))
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
}

/// The saved text, or the built-in one when nothing is saved, so the panel
/// shows the code that is really used.
fn effective(saved: &serde_json::Value, id: &str, key: &str, default: &str) -> String {
    let text = saved_text(saved, id, key);
    if text.trim().is_empty() {
        default.to_string()
    } else {
        text
    }
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<TemplatesView>, ApiError> {
    user.require("settings.notifications")?;
    let settings = notifications::load(&state.db).await?;
    let templates = notification_templates::TEMPLATES
        .iter()
        .map(|template| TemplateView {
            id: template.id,
            label: template.label,
            account: template.account,
            enabled: notification_templates::is_enabled(&settings.templates, template.id),
            can_disable: notification_templates::can_disable(template),
            custom: ["title", "body", "email_subject", "email_body"]
                .iter()
                .any(|key| !saved_text(&settings.templates, template.id, key).is_empty()),
            default_title: template.title,
            default_body: template.body,
            default_email_subject: notification_templates::default_email_subject(template),
            default_email_body: notification_templates::default_email_body(template),
            email_subject: effective(
                &settings.templates,
                template.id,
                "email_subject",
                notification_templates::default_email_subject(template),
            ),
            email_body: effective(
                &settings.templates,
                template.id,
                "email_body",
                &notification_templates::default_email_body(template),
            ),
            vars: vars(template.vars)
                .into_iter()
                .chain(vars(notification_templates::common(template)))
                .collect(),
            title: effective(&settings.templates, template.id, "title", template.title),
            body: effective(&settings.templates, template.id, "body", template.body),
        })
        .collect();
    Ok(Json(TemplatesView { templates }))
}

#[derive(Deserialize)]
pub struct TemplateBody {
    id: String,
    title: String,
    body: String,
    /// The notification's own email; empty uses the built-in email.
    #[serde(default)]
    email_subject: String,
    #[serde(default)]
    email_body: String,
    /// Only when saving: whether the message is sent. Missing keeps it.
    #[serde(default)]
    enabled: Option<bool>,
}

/// Saves one template. Empty title and text go back to the built-in message.
pub async fn save(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<TemplateBody>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.notifications")?;
    let Some(template) = notification_templates::find(&body.id) else {
        return Err(ApiError::BadRequest(format!(
            "Unknown notification: {}",
            body.id
        )));
    };
    // Text that is the same as the built-in template isn't stored, so later
    // improvements to the built-in wording still reach it.
    let unless_default = |value: &str, default: &str| -> String {
        let value = value.trim();
        if value == default.trim() {
            String::new()
        } else {
            value.to_string()
        }
    };
    let title = unless_default(&body.title, template.title);
    let text = unless_default(&body.body, template.body);
    let email_subject = unless_default(
        &body.email_subject,
        notification_templates::default_email_subject(template),
    );
    let email_body = unless_default(
        &body.email_body,
        &notification_templates::default_email_body(template),
    );

    let mut tx = state.db.begin().await?;
    let (saved,): (serde_json::Value,) =
        sqlx::query_as("SELECT templates FROM notification_settings FOR UPDATE")
            .fetch_one(&mut *tx)
            .await?;
    let mut map = saved.as_object().cloned().unwrap_or_default();
    let mut entry = map
        .get(template.id)
        .and_then(|entry| entry.as_object())
        .cloned()
        .unwrap_or_default();
    for (key, value) in [
        ("title", &title),
        ("body", &text),
        ("email_subject", &email_subject),
        ("email_body", &email_body),
    ] {
        if value.is_empty() {
            entry.remove(key);
        } else {
            entry.insert(key.into(), json!(value));
        }
    }
    match body.enabled {
        Some(false) => {
            entry.insert("enabled".into(), json!(false));
        }
        Some(true) => {
            entry.remove("enabled");
        }
        None => {}
    }
    let check = json!({ template.id: entry }).to_string();
    notification_templates::validate(&check).map_err(ApiError::BadRequest)?;
    let reset =
        title.is_empty() && text.is_empty() && email_subject.is_empty() && email_body.is_empty();
    if entry.is_empty() {
        map.remove(template.id);
    } else {
        map.insert(template.id.to_string(), serde_json::Value::Object(entry));
    }
    sqlx::query("UPDATE notification_settings SET templates = $1, updated_at = now()")
        .bind(serde_json::Value::Object(map))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let action = match body.enabled {
        Some(false) => "turned off",
        _ if reset => "reset",
        _ => "changed",
    };
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "changed",
        None,
        "notifications",
        Some(json!({ "template": template.label, "template_action": action })),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct Preview {
    title: String,
    body: String,
    /// Only when the email has its own subject or body.
    email_subject: Option<String>,
    email_html: Option<String>,
    #[serde(skip)]
    email_text: Option<String>,
}

/// The template filled with sample values and the name of the person who
/// looks at it. Empty parts show the built-in text.
fn render_sample(body: &TemplateBody, site: String, username: &str) -> Result<Preview, ApiError> {
    let Some(template) = notification_templates::find(&body.id) else {
        return Err(ApiError::BadRequest(format!(
            "Unknown notification: {}",
            body.id
        )));
    };
    let body_max = if template.account {
        notification_templates::EMAIL_BODY_MAX
    } else {
        notification_templates::BODY_MAX
    };
    if body.title.chars().count() > notification_templates::TITLE_MAX
        || body.email_subject.chars().count() > notification_templates::TITLE_MAX
        || body.body.chars().count() > body_max
        || body.email_body.chars().count() > notification_templates::EMAIL_BODY_MAX
    {
        return Err(ApiError::BadRequest(
            "A subject or title can be at most 256 characters, a message 2000 and an email 20000"
                .into(),
        ));
    }
    let mut sample = notification_templates::sample_vars(template);
    sample.insert("site".to_string(), site);
    if sample.contains_key("username") {
        sample.insert("username".to_string(), username.to_string());
    }
    let render = |source: &str, fallback: &str| -> Result<String, ApiError> {
        let source = if source.trim().is_empty() {
            fallback
        } else {
            source
        };
        notification_templates::render(source, &sample).map_err(ApiError::BadRequest)
    };
    let pick = |source: &str, fallback: &'static str| -> String {
        if source.trim().is_empty() {
            fallback.to_string()
        } else {
            source.to_string()
        }
    };
    let html = |source: &str| -> Result<String, ApiError> {
        notification_templates::render_email_html(source, &sample).map_err(ApiError::BadRequest)
    };
    let title = render(&body.title, template.title)?;
    let text = render(&body.body, template.body)?;
    if template.account {
        let source = pick(&body.body, template.body);
        return Ok(Preview {
            email_subject: Some(title.clone()),
            email_html: Some(html(&source)?),
            email_text: Some(text.clone()),
            title,
            body: text,
        });
    }
    let mut preview = Preview {
        title,
        body: text,
        email_subject: None,
        email_html: None,
        email_text: None,
    };
    let default_body = notification_templates::default_email_body(template);
    let subject_source = pick(
        &body.email_subject,
        notification_templates::default_email_subject(template),
    );
    let body_source = if body.email_body.trim().is_empty() {
        default_body
    } else {
        body.email_body.clone()
    };
    preview.email_subject = Some(render(&subject_source, "")?);
    preview.email_html = Some(html(&body_source)?);
    preview.email_text = Some(render(&body_source, "")?);
    Ok(preview)
}

pub async fn preview(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<TemplateBody>,
) -> Result<Json<Preview>, ApiError> {
    user.require("settings.notifications")?;
    let site = notifications::site_name(&state.db).await;
    let mut preview = render_sample(&body, site, &user.username)?;
    // The whole email as it arrives: the logo at the top and the parts that
    // are always added, like the button or the code.
    if let Some(html) = preview.email_html.take() {
        let brand = crate::email_layout::brand(&state.db).await.for_preview();
        let mut page = brand.content(&html);
        let account = notification_templates::find(&body.id)
            .map(|template| template.account)
            .unwrap_or(false);
        if account {
            page.push_str(&account_extras(&brand, &body.id));
        } else {
            page.push_str(&crate::email_layout::note(
                "The details, like the status and the affected services, are added here.",
            ));
            page.push_str(&brand.button("#", "View on the status page"));
        }
        preview.email_html = Some(brand.page(&page));
    }
    Ok(Json(preview))
}

/// The parts the server adds to an account email, like the reset button or
/// the code, with sample values.
fn account_extras(brand: &crate::email_layout::Brand, id: &str) -> String {
    match id {
        "password_reset" => brand.button("#", "Choose a new password"),
        "user_invite" => {
            let mut html = brand.button("#", super::invites::ACCEPT_BUTTON);
            html.push_str(&crate::email_layout::note(&super::invites::invite_note()));
            html
        }
        "sign_in_code" => r#"<p style="margin:0 0 16px;font-size:32px;font-weight:700;letter-spacing:6px;color:#0f172a">482913</p>"#.to_string(),
        "subscribe_confirm" => {
            let mut html = brand.button("#", crate::routes::subscribe::confirm_label(false));
            html.push_str(&crate::email_layout::note(&crate::routes::subscribe::confirm_note()));
            html
        }
        "subscribe_welcome" => {
            let mut html = brand.button("#", crate::routes::subscribe::WELCOME_BUTTON);
            let (stop, _) = crate::subscribers::stop_footer("Example Status", "#");
            html.push_str(&crate::subscribers::stop_paragraph(&stop));
            html
        }
        _ => String::new(),
    }
}

/// Sends the template with sample values to every channel and by email.
pub async fn test(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<TemplateBody>,
) -> Result<Json<TestSent>, ApiError> {
    user.require("settings.notifications")?;
    let site = notifications::site_name(&state.db).await;
    let preview = render_sample(&body, site.clone(), &user.username)?;
    let is_account = notification_templates::find(&body.id)
        .map(|template| template.account)
        .unwrap_or(false);
    if is_account {
        let (Some(to), Some(_)) = (user.email.clone(), mailer::config()) else {
            return Err(ApiError::BadRequest(
                "Add an email address to your profile and set up email first".into(),
            ));
        };
        let brand = crate::email_layout::brand(&state.db).await;
        let mut html = brand.content(preview.email_html.as_deref().unwrap_or_default());
        html.push_str(&account_extras(&brand, &body.id));
        html.push_str(&crate::email_layout::note(
            "This is a test of an account email, filled in with sample values.",
        ));
        let title = format!("Test: {}", preview.title);
        let email = mailer::Email {
            to,
            subject: format!("[{site}] {title}"),
            html: brand.page(&html),
            text: preview.body.clone(),
            site_name: site,
            unsubscribe: None,
        };
        notifications::send_logged_email(&state.db, "test", &title, email).await;
        return Ok(Json(TestSent {
            sent: vec!["your email"],
        }));
    }
    let sent = notifications::send_template_test(
        &state.db,
        user.email.clone(),
        &body.id,
        preview.title,
        preview.body,
        notification_templates::EmailParts {
            subject: preview.email_subject,
            html: preview.email_html,
            text: preview.email_text,
        },
    )
    .await
    .map_err(|e| ApiError::BadRequest(format!("The test could not be sent: {e:#}")))?;
    if sent.is_empty() {
        return Err(ApiError::BadRequest(
            "Set up a channel or email first".into(),
        ));
    }
    Ok(Json(TestSent { sent }))
}
