//! Invites: an admin sets the roles and permissions, the person picks a
//! username and password with a one-time link.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::activity;
use crate::auth::{self, CurrentUser};
use crate::error::ApiError;
use crate::login_guard;
use crate::mailer;
use crate::site_settings;
use crate::state::AppState;

use super::users::{
    admin_notice, assignable_roles, direct_permissions, email_taken, require_super_to_change,
    set_roles, validate_password, validate_username,
};

/// How long an invite link works.
pub const INVITE_DAYS: i32 = 7;

#[derive(Deserialize)]
pub struct CreateInvite {
    email: String,
    #[serde(default)]
    role_ids: Vec<i64>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    super_user: bool,
    #[serde(default)]
    two_factor_required: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct InviteRow {
    id: i64,
    email: String,
    role_names: Vec<String>,
    super_user: bool,
    invited_by_name: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct CreatedInvite {
    /// The full link when the status page address is known, else only the path.
    link: Option<String>,
    path: String,
    emailed: bool,
}

#[derive(Deserialize)]
pub struct TokenQuery {
    token: String,
}

#[derive(Serialize)]
pub struct InviteCheck {
    valid: bool,
    email: Option<String>,
    site_name: String,
}

#[derive(Deserialize)]
pub struct AcceptInvite {
    token: String,
    username: String,
    password: String,
}

#[derive(sqlx::FromRow)]
struct PendingInvite {
    id: i64,
    email: String,
    role_ids: Vec<i64>,
    permissions: Vec<String>,
    super_user: bool,
    two_factor_required: bool,
    invited_by: Option<i64>,
    invited_by_name: String,
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
}

fn invite_path(token: &str) -> String {
    format!("/manage/invite?token={token}")
}

async fn site_name(db: &PgPool) -> String {
    site_settings::all(db)
        .await
        .ok()
        .and_then(|mut values| values.remove(site_settings::SITE_NAME))
        .unwrap_or_else(|| "AeroStat".to_string())
}

const INVITE_COLUMNS: &str = r#"
    i.id, i.email, i.super_user, i.invited_by_name, i.created_at, i.expires_at,
    COALESCE(ARRAY(SELECT r.name FROM roles r WHERE r.id = ANY(i.role_ids) ORDER BY r.name), '{}') AS role_names
"#;

#[derive(Serialize)]
pub struct InviteList {
    invites: Vec<InviteRow>,
    /// Email and the status page address are set up, so invites are emailed.
    email_ready: bool,
}

/// Invites that still work, newest first.
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<InviteList>, ApiError> {
    user.require("users.create")?;
    let query = format!(
        "SELECT {INVITE_COLUMNS} FROM invites i WHERE i.expires_at > now() ORDER BY i.created_at DESC"
    );
    let rows: Vec<InviteRow> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .fetch_all(&state.db)
        .await?;
    Ok(Json(InviteList {
        invites: rows,
        email_ready: super::password_reset::available(&state.db).await,
    }))
}

/// Makes an invite and emails the link when email is set up. Inviting the same
/// address again replaces the old link.
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<CreateInvite>,
) -> Result<(StatusCode, Json<CreatedInvite>), ApiError> {
    user.require("users.create")?;
    let Some(email) = super::profile::clean_email(Some(body.email))? else {
        return Err(ApiError::BadRequest("Enter an email address".into()));
    };
    let role_ids = assignable_roles(&state.db, &user, &body.role_ids).await?;
    let permissions = direct_permissions(&user, &body.permissions)?;
    if body.super_user {
        require_super_to_change(&user)?;
    }
    let taken: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE lower(email) = lower($1))")
            .bind(&email)
            .fetch_one(&state.db)
            .await?;
    if taken {
        return Err(email_taken());
    }

    let token = crate::subscribers::new_token();
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM invites WHERE lower(email) = lower($1) OR expires_at < now() - interval '30 days'")
        .bind(&email)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        r#"
        INSERT INTO invites (email, token_hash, role_ids, permissions, super_user, two_factor_required,
            invited_by, invited_by_name, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(days => $9))
        "#,
    )
    .bind(&email)
    .bind(hash_token(&token))
    .bind(&role_ids)
    .bind(&permissions)
    .bind(body.super_user)
    .bind(body.two_factor_required)
    .bind(user.id)
    .bind(&user.username)
    .bind(INVITE_DAYS)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let path = invite_path(&token);
    let link = site_settings::public_url(&state.db)
        .await
        .map(|base| format!("{}{path}", base.trim_end_matches('/')));
    let mut emailed = false;
    if let Some(link) = &link {
        if mailer::config().is_some() {
            match send_invite(&state.db, &email, &user.username, link).await {
                Ok(()) => emailed = true,
                Err(e) => tracing::warn!("Could not send an invite email: {e:#}"),
            }
        }
    }

    activity::record(
        &state.db,
        &user,
        "users",
        "invited a user",
        None,
        &email,
        Some(json!({
            "email": email,
            "super_user": body.super_user,
            "permissions": permissions,
            "two_factor_required": body.two_factor_required,
            "emailed": emailed,
        })),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(CreatedInvite {
            link,
            path,
            emailed,
        }),
    ))
}

/// Withdraws an invite, so its link stops working.
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("users.create")?;
    let email: Option<String> =
        sqlx::query_scalar("DELETE FROM invites WHERE id = $1 RETURNING email")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let Some(email) = email else {
        return Err(ApiError::NotFound);
    };
    activity::record(
        &state.db,
        &user,
        "users",
        "withdrew an invite",
        None,
        &email,
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn send_invite(db: &PgPool, to: &str, inviter: &str, link: &str) -> anyhow::Result<()> {
    let site = site_name(db).await;
    let mut vars = std::collections::BTreeMap::new();
    vars.insert("inviter".to_string(), inviter.to_string());
    vars.insert("email".to_string(), to.to_string());
    let mail = crate::notification_templates::account_email(db, "user_invite", vars, &site).await;
    let note = invite_note();
    let text = format!(
        "{}\n\nCreate your account here:\n\n{link}\n\n{note}",
        mail.text
    );
    let brand = crate::email_layout::brand(db).await;
    let mut body = brand.content(&mail.html);
    body.push_str(&brand.button(link, ACCEPT_BUTTON));
    body.push_str(&crate::email_layout::note(&note));
    let html = brand.page(&body);
    crate::notifications::send_logged_email(
        db,
        "invite",
        &mail.subject,
        mailer::Email {
            to: to.to_string(),
            subject: format!("[{site}] {}", mail.subject),
            html,
            text,
            site_name: site,
            unsubscribe: None,
        },
    )
    .await;
    Ok(())
}

pub const ACCEPT_BUTTON: &str = "Create your account";

pub fn invite_note() -> String {
    format!(
        "The link works once, for {INVITE_DAYS} days. If you didn't expect this, you can ignore this email."
    )
}

/// Whether a link still works, so the page can say so before someone fills it in.
pub async fn check(
    State(state): State<AppState>,
    Query(query): Query<TokenQuery>,
) -> Result<Json<InviteCheck>, ApiError> {
    let email: Option<String> = sqlx::query_scalar(
        "SELECT email FROM invites WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(hash_token(&query.token))
    .fetch_optional(&state.db)
    .await?;
    Ok(Json(InviteCheck {
        valid: email.is_some(),
        email,
        site_name: site_name(&state.db).await,
    }))
}

/// Creates the account with what the admin picked, and uses up the link.
pub async fn accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AcceptInvite>,
) -> Result<StatusCode, ApiError> {
    let ip = login_guard::client_ip(&headers);
    let limits = state.login_limits;
    login_guard::check(&state.redis, &limits, &ip, None).await?;
    let username = body.username.trim().to_lowercase();
    validate_username(&username)?;
    validate_password(&body.password)?;

    let expired = || {
        ApiError::BadRequest(
            "This invite has expired or was already used. Ask for a new one.".into(),
        )
    };
    let invite: Option<PendingInvite> =
        sqlx::query_as(
            r#"
            SELECT id, email, role_ids, permissions, super_user, two_factor_required, invited_by, invited_by_name
            FROM invites WHERE token_hash = $1 AND expires_at > now()
            "#,
        )
        .bind(hash_token(&body.token))
        .fetch_optional(&state.db)
        .await?;
    let Some(PendingInvite {
        id: invite_id,
        email,
        role_ids,
        permissions,
        super_user,
        two_factor_required,
        invited_by,
        invited_by_name: inviter,
    }) = invite
    else {
        login_guard::record_failure(&state.redis, &limits, &ip, None).await;
        return Err(expired());
    };

    let password_hash = auth::hash_password(body.password).await?;
    let mut tx = state.db.begin().await?;
    let used = sqlx::query("DELETE FROM invites WHERE id = $1")
        .bind(invite_id)
        .execute(&mut *tx)
        .await?;
    if used.rows_affected() == 0 {
        return Err(expired());
    }
    let created: Result<(i64,), sqlx::Error> = sqlx::query_as(
        r#"
        INSERT INTO users (username, password_hash, email, permissions, super_user, two_factor_required, email_events)
        VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $5 THEN ARRAY['admin_update_available'] ELSE '{}'::text[] END)
        RETURNING id
        "#,
    )
    .bind(&username)
    .bind(&password_hash)
    .bind(&email)
    .bind(&permissions)
    .bind(super_user)
    .bind(two_factor_required)
    .fetch_one(&mut *tx)
    .await;
    let id = match created {
        Ok((id,)) => id,
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            if e.constraint().unwrap_or("").contains("email") {
                return Err(email_taken());
            }
            return Err(ApiError::Conflict(format!(
                "Username '{username}' is already taken"
            )));
        }
        Err(e) => return Err(e.into()),
    };
    // A role deleted after the invite was sent is skipped.
    let roles: Vec<i64> = sqlx::query_scalar("SELECT id FROM roles WHERE id = ANY($1)")
        .bind(&role_ids)
        .fetch_all(&mut *tx)
        .await?;
    set_roles(&mut tx, id, &roles).await?;
    tx.commit().await?;

    activity::record_account(
        &state.db,
        Some(id),
        &username,
        "accepted an invite",
        &ip,
        Some(json!({ "email": email, "invited_by": inviter })),
    )
    .await;
    if let Some(inviter_id) = invited_by {
        let actor: Option<CurrentUser> = auth::load_user(&state.db, inviter_id).await.ok();
        if let Some(actor) = actor {
            admin_notice(
                &state.db,
                &actor,
                "admin_users",
                format!("{username} accepted the invite from {inviter}"),
                "/manage/users",
            );
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
