//! Subscribing to updates by email from the status page. A sign-up only
//! counts after the confirm link in the email is used, and every answer is the
//! same whether an address is known or not.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::auth::hash_token;
use crate::error::ApiError;
use crate::login_guard;
use crate::mailer;
use crate::site_settings;
use crate::state::AppState;
use crate::subscribers::{self, Choice, CONFIRM_DAYS};

/// Sign-ups per IP address per hour.
const MAX_PER_IP: i64 = 10;
const IP_WINDOW_SECONDS: i64 = 3600;
/// One confirm email per address in this time, so nobody can flood an inbox.
const EMAIL_COOLDOWN_SECONDS: i64 = 300;

#[derive(Serialize)]
pub struct Options {
    groups: Vec<Choice>,
}

/// What people can pick in the sign-up form.
pub async fn options(State(state): State<AppState>) -> Result<Json<Options>, ApiError> {
    if !subscribers::available(&state.db).await {
        return Err(ApiError::NotFound);
    }
    Ok(Json(Options {
        groups: subscribers::choices(&state.db).await?,
    }))
}

#[derive(Deserialize)]
pub struct SubscribeBody {
    email: String,
    /// None for everything.
    groups: Option<Vec<String>>,
}

pub async fn subscribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SubscribeBody>,
) -> Result<StatusCode, ApiError> {
    if !subscribers::available(&state.db).await {
        return Err(ApiError::BadRequest(
            "Updates by email are not available.".into(),
        ));
    }
    let email = body.email.trim().to_lowercase();
    if email.len() > 254 || !mailer::is_valid_address(&email) {
        return Err(ApiError::BadRequest("Enter a valid email address.".into()));
    }
    let choices = subscribers::choices(&state.db).await?;
    let groups = match body.groups {
        None => None,
        Some(picked) => {
            let ids: Vec<String> = choices
                .iter()
                .filter(|choice| picked.contains(&choice.id))
                .map(|choice| choice.id.clone())
                .collect();
            if ids.is_empty() {
                return Err(ApiError::BadRequest(
                    "Pick at least one part of the page, or Everything.".into(),
                ));
            }
            Some(ids)
        }
    };

    let ip = login_guard::client_ip(&headers);
    check_ip_limit(&state, &ip).await?;
    if !may_email(&state, &email).await {
        return Ok(StatusCode::ACCEPTED);
    }

    let confirm = subscribers::new_token();
    let (existing, token): (bool, String) = sqlx::query_as(
        r#"
        INSERT INTO subscribers (email, token, pending_hash, pending_group_ids, pending_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (email) DO UPDATE SET
            pending_hash = EXCLUDED.pending_hash,
            pending_group_ids = EXCLUDED.pending_group_ids,
            pending_at = now()
        RETURNING subscribers.confirmed_at IS NOT NULL, subscribers.token
        "#,
    )
    .bind(&email)
    .bind(subscribers::new_token())
    .bind(hash_token(&confirm))
    .bind(&groups)
    .fetch_one(&state.db)
    .await?;

    let db = state.db.clone();
    let labels = subscribers::labels(&groups, &choices);
    tokio::spawn(async move {
        if let Err(e) = send_confirm(&db, &email, &confirm, &token, labels, existing).await {
            tracing::warn!("Could not send a subscribe confirmation to {email}: {e}");
        }
    });
    Ok(StatusCode::ACCEPTED)
}

async fn check_ip_limit(state: &AppState, ip: &str) -> Result<(), ApiError> {
    let key = format!("subscribe:ip:{}", login_guard::limit_address(ip));
    let count: anyhow::Result<i64> = async {
        let mut conn = state.redis.get().await?;
        let count: i64 = deadpool_redis::redis::AsyncCommands::incr(&mut conn, &key, 1).await?;
        if count == 1 {
            deadpool_redis::redis::AsyncCommands::expire::<_, ()>(
                &mut conn,
                &key,
                IP_WINDOW_SECONDS,
            )
            .await?;
        }
        Ok(count)
    }
    .await;
    match count {
        Ok(count) if count > MAX_PER_IP => Err(ApiError::TooManyRequests(
            "Too many sign-ups from your network. Try again in an hour.".into(),
        )),
        Ok(_) => Ok(()),
        Err(e) => {
            tracing::warn!("Could not count a sign-up: {e}");
            Ok(())
        }
    }
}

/// True the first time in a few minutes for this address.
async fn may_email(state: &AppState, email: &str) -> bool {
    let key = format!("subscribe:email:{}", hash_token(email));
    let result: anyhow::Result<bool> = async {
        let mut conn = state.redis.get().await?;
        let set: Option<String> = deadpool_redis::redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("NX")
            .arg("EX")
            .arg(EMAIL_COOLDOWN_SECONDS)
            .query_async(&mut conn)
            .await?;
        Ok(set.is_some())
    }
    .await;
    result.unwrap_or(true)
}

/// What the visitor picked, in words.
fn chosen(labels: &Option<Vec<String>>) -> String {
    match labels {
        None => "everything on the status page".to_string(),
        Some(names) => names.join(", "),
    }
}

/// One email to a subscriber: a heading, a line of text, a button and an
/// optional note, with the Stop these emails line at the bottom like every
/// update.
struct SubscriberMail<'a> {
    to: &'a str,
    token: &'a str,
    title: String,
    intro: String,
    button: (String, &'a str),
    note: Option<String>,
}

async fn send_subscriber_mail(
    db: &sqlx::PgPool,
    base: &str,
    mail: SubscriberMail<'_>,
) -> anyhow::Result<()> {
    let site = crate::notifications::site_name(db).await;
    let links = subscribers::stop_links(base, mail.token);
    let (stop_html, stop_text) = subscribers::stop_footer(&site, &links.page);
    let brand = crate::email_layout::brand(db).await;
    let (link, label) = &mail.button;
    let mut body = crate::email_layout::heading(&mail.title);
    body.push_str(&crate::email_layout::paragraph(&mail.intro));
    body.push_str(&brand.button(link, label));
    let mut text = format!("{}\n\n{}\n\n{label}: {link}\n\n", mail.title, mail.intro);
    if let Some(note) = &mail.note {
        body.push_str(&crate::email_layout::note(note));
        text.push_str(note);
        text.push_str("\n\n");
    }
    body.push_str(&format!(
        r#"<p class="sub" style="margin:16px 0 0;font-size:12px;line-height:1.5;color:#64748b">{stop_html}</p>"#
    ));
    text.push_str("--\n");
    text.push_str(&stop_text);
    mailer::send(mailer::Email {
        to: mail.to.to_string(),
        subject: format!("[{site}] {}", mail.title),
        html: brand.page(&body),
        text,
        site_name: site,
        unsubscribe: Some(links.one_click),
    })
    .await
}

async fn status_page(db: &sqlx::PgPool) -> anyhow::Result<String> {
    site_settings::public_url(db)
        .await
        .map(|url| url.trim_end_matches('/').to_string())
        .ok_or_else(|| anyhow::anyhow!("The status page address is not set"))
}

async fn send_confirm(
    db: &sqlx::PgPool,
    to: &str,
    confirm: &str,
    token: &str,
    labels: Option<Vec<String>>,
    existing: bool,
) -> anyhow::Result<()> {
    let base = status_page(db).await?;
    let link = format!("{base}/subscribe/confirm?token={confirm}");
    let site = crate::notifications::site_name(db).await;
    let what = chosen(&labels);
    let (title, intro, button) = if existing {
        (
            "Confirm your new choices".to_string(),
            format!("Confirm that you want to change which updates from {site} you get by email. Your new choice: {what}."),
            "Confirm my choices",
        )
    } else {
        (
            "Confirm your email".to_string(),
            format!("Confirm that you want an email from {site} when an outage or maintenance is posted. Your choice: {what}."),
            "Confirm my email",
        )
    };
    let note = format!(
        "The link works for {CONFIRM_DAYS} days. If this wasn't you, ignore this email and nothing changes."
    );
    send_subscriber_mail(
        db,
        &base,
        SubscriberMail {
            to,
            token,
            title,
            intro,
            button: (link, button),
            note: Some(note),
        },
    )
    .await
}

/// Sent right after the link is clicked, so people know it worked and have
/// the stop link at hand.
async fn send_welcome(
    db: &sqlx::PgPool,
    to: &str,
    token: &str,
    labels: Option<Vec<String>>,
    first_time: bool,
) -> anyhow::Result<()> {
    let base = status_page(db).await?;
    let site = crate::notifications::site_name(db).await;
    let what = chosen(&labels);
    let (title, intro) = if first_time {
        (
            "You get updates by email".to_string(),
            format!("You now get an email from {site} when an outage or maintenance is posted. Your choice: {what}."),
        )
    } else {
        (
            "Your new choices are saved".to_string(),
            format!("You now get emails from {site} about: {what}."),
        )
    };
    send_subscriber_mail(
        db,
        &base,
        SubscriberMail {
            to,
            token,
            title,
            intro,
            button: (base.clone(), "View the status page"),
            note: None,
        },
    )
    .await
}

#[derive(Deserialize)]
pub struct ConfirmBody {
    token: String,
}

#[derive(Serialize)]
pub struct Confirmed {
    email: String,
    /// The picked parts of the page, or None for everything.
    groups: Option<Vec<String>>,
}

pub async fn confirm(
    State(state): State<AppState>,
    Json(body): Json<ConfirmBody>,
) -> Result<Json<Confirmed>, ApiError> {
    let token = body.token.trim();
    if !subscribers::valid_token(token) {
        return Err(expired());
    }
    let row: Option<(String, Option<Vec<String>>, String, bool)> = sqlx::query_as(
        r#"
        WITH found AS (
            SELECT id, confirmed_at IS NULL AS first_time FROM subscribers
            WHERE pending_hash = $1 AND pending_at > now() - make_interval(days => $2)
            FOR UPDATE
        )
        UPDATE subscribers SET
            confirmed_at = COALESCE(subscribers.confirmed_at, now()),
            group_ids = pending_group_ids,
            pending_hash = NULL,
            pending_group_ids = NULL,
            pending_at = NULL
        FROM found
        WHERE subscribers.id = found.id
        RETURNING subscribers.email, subscribers.group_ids, subscribers.token, found.first_time
        "#,
    )
    .bind(hash_token(token))
    .bind(CONFIRM_DAYS)
    .fetch_optional(&state.db)
    .await?;
    let (email, groups, token, first_time) = row.ok_or_else(expired)?;
    let choices = subscribers::choices(&state.db).await?;
    let labels = subscribers::labels(&groups, &choices);
    let db = state.db.clone();
    let to = email.clone();
    let picked = labels.clone();
    tokio::spawn(async move {
        if let Err(e) = send_welcome(&db, &to, &token, picked, first_time).await {
            tracing::warn!("Could not send the welcome email to {to}: {e}");
        }
    });
    Ok(Json(Confirmed {
        email,
        groups: labels,
    }))
}

fn expired() -> ApiError {
    ApiError::BadRequest(
        "This link has expired or was already used. Sign up again on the status page.".into(),
    )
}

#[derive(Serialize)]
pub struct Subscription {
    email: String,
}

/// The address behind an unsubscribe link, for the page that asks to confirm.
pub async fn lookup(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Subscription>, ApiError> {
    if !subscribers::valid_token(&token) {
        return Err(ApiError::NotFound);
    }
    let email: Option<String> =
        sqlx::query_scalar("SELECT email FROM subscribers WHERE token = $1")
            .bind(&token)
            .fetch_optional(&state.db)
            .await?;
    Ok(Json(Subscription {
        email: email.ok_or(ApiError::NotFound)?,
    }))
}

/// Removes the subscription. Also the target of the one-click Unsubscribe
/// button in mail apps, so it always answers 204.
pub async fn unsubscribe(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<StatusCode, ApiError> {
    if subscribers::valid_token(&token) {
        sqlx::query("DELETE FROM subscribers WHERE token = $1")
            .bind(&token)
            .execute(&state.db)
            .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
