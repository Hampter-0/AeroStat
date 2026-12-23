//! The private status page. One shared password, stored as an argon2 hash. A
//! random key signs the visitor cookie, so a new password logs every visitor
//! out. None of these keys are in `site_settings::KEYS`.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use deadpool_redis::redis::AsyncCommands;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::{hash_password, verify_password, CurrentUser};
use crate::error::ApiError;
use crate::state::AppState;
use crate::status_pages::Scope;
use crate::{activity, login_guard, site_settings};

pub const PRIVATE_PAGE: &str = "private_page";
const PAGE_PASSWORD: &str = "page_password";
const PAGE_KEY: &str = "page_key";

const MAX_FAILURES: i64 = 10;
const FAILURE_WINDOW: i64 = 15 * 60;

async fn value(db: &PgPool, key: &str) -> Option<String> {
    site_settings::get(db, key).await.ok().flatten()
}

/// Whether visitors need the password. Only true once a password is set.
pub async fn is_private(db: &PgPool, scope: &Scope) -> bool {
    if let Some(page) = scope.page() {
        return page.is_private();
    }
    value(db, PRIVATE_PAGE).await.is_some_and(|on| on == "true")
        && value(db, PAGE_PASSWORD).await.is_some()
}

/// The password hash and cookie key of a page, once a password is set.
async fn secrets(db: &PgPool, scope: &Scope) -> Option<(String, String)> {
    if let Some(page) = scope.page() {
        return Some((page.password_hash.clone()?, page.page_key.clone()?));
    }
    Some((value(db, PAGE_PASSWORD).await?, value(db, PAGE_KEY).await?))
}

/// Refuses a password that is too short or long, or missing when `needed`.
/// Empty means it stays the same.
pub fn check_password(password: &str, needed: bool) -> Result<(), ApiError> {
    if password.is_empty() {
        if needed {
            return Err(ApiError::BadRequest(
                "Set a password to make the status page private.".into(),
            ));
        }
        return Ok(());
    }
    if password.chars().count() < 6 {
        return Err(ApiError::BadRequest(
            "The password needs at least 6 characters.".into(),
        ));
    }
    if password.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "The password can be at most 200 characters.".into(),
        ));
    }
    Ok(())
}

fn sign(key: &str) -> String {
    let mut mac =
        Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes()).expect("HMAC takes any key length");
    // The old name stays: another text here closes every private page again.
    mac.update(b"aerostat-status-page");
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

#[derive(Serialize)]
pub struct Overview {
    enabled: bool,
    has_password: bool,
}

pub async fn overview(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Overview>, ApiError> {
    user.require("settings.general")?;
    Ok(Json(Overview {
        enabled: value(&state.db, PRIVATE_PAGE)
            .await
            .is_some_and(|on| on == "true"),
        has_password: value(&state.db, PAGE_PASSWORD).await.is_some(),
    }))
}

#[derive(Deserialize)]
pub struct UpdateBody {
    enabled: bool,
    password: Option<String>,
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<UpdateBody>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.general")?;
    let password = body.password.unwrap_or_default();
    let has_password = value(&state.db, PAGE_PASSWORD).await.is_some();
    check_password(&password, body.enabled && !has_password)?;
    let mut tx = state.db.begin().await?;
    if !password.is_empty() {
        let hash = hash_password(password).await.map_err(ApiError::Internal)?;
        site_settings::store(&mut *tx, PAGE_PASSWORD, &hash).await?;
        let key = crate::secrets::base64(&crate::secrets::random_bytes(32));
        site_settings::store(&mut *tx, PAGE_KEY, &key).await?;
    }
    let on = if body.enabled { "true" } else { "" };
    site_settings::store(&mut *tx, PRIVATE_PAGE, on).await?;
    tx.commit().await?;
    crate::site_settings::forget();
    let action = if body.enabled {
        "made the status page private"
    } else {
        "made the status page public"
    };
    activity::record(
        &state.db,
        &user,
        "settings",
        action,
        None,
        "Status page",
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct UnlockBody {
    password: String,
}

#[derive(Serialize)]
pub struct Unlocked {
    token: String,
}

async fn count_failure(state: &AppState, key: &str) -> i64 {
    let result: anyhow::Result<i64> = async {
        let mut conn = state.redis.get().await?;
        let count: i64 = conn.incr(key, 1).await?;
        if count == 1 {
            conn.expire::<_, ()>(key, FAILURE_WINDOW).await?;
        }
        Ok(count)
    }
    .await;
    result.unwrap_or(0)
}

async fn failures(state: &AppState, key: &str) -> i64 {
    let result: anyhow::Result<i64> = async {
        let mut conn = state.redis.get().await?;
        let count: Option<i64> = conn.get(key).await?;
        Ok(count.unwrap_or(0))
    }
    .await;
    result.unwrap_or(0)
}

/// Checks the shared password and hands back the cookie value.
pub async fn unlock(
    State(state): State<AppState>,
    scope: Scope,
    headers: HeaderMap,
    Json(body): Json<UnlockBody>,
) -> Result<Json<Unlocked>, ApiError> {
    let ip = login_guard::client_ip(&headers);
    let limit_key = format!("page_access:{}", login_guard::limit_address(&ip));
    if failures(&state, &limit_key).await >= MAX_FAILURES {
        return Err(ApiError::TooManyRequests(
            "Too many wrong passwords. Try again in 15 minutes.".into(),
        ));
    }
    let Some((hash, key)) = secrets(&state.db, &scope).await else {
        return Err(ApiError::NotFound);
    };
    if body.password.is_empty()
        || body.password.len() > 1000
        || !verify_password(body.password, hash).await
    {
        count_failure(&state, &limit_key).await;
        return Err(ApiError::Unauthorized);
    }
    Ok(Json(Unlocked { token: sign(&key) }))
}

#[derive(Deserialize)]
pub struct CheckBody {
    #[serde(default)]
    token: String,
    #[serde(default)]
    session: String,
}

async fn signed_in(db: &PgPool, session: &str) -> bool {
    if session.is_empty() {
        return false;
    }
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM sessions s JOIN users u ON u.id = s.user_id WHERE s.token_hash = $1 AND s.expires_at > now() AND NOT u.suspended)",
    )
    .bind(crate::auth::hash_token(session))
    .fetch_one(db)
    .await
    .unwrap_or(false)
}

/// Whether a visitor may see the page: always while it is public (204), else
/// with the cookie from its password form or a panel session (200, so the
/// frontend can tell search engines to skip the page). The frontend also
/// passes on an `Authorization` header, so scripts can read the status API
/// with a key that has the Status API scope.
pub async fn check(
    State(state): State<AppState>,
    scope: Scope,
    headers: HeaderMap,
    Json(body): Json<CheckBody>,
) -> StatusCode {
    if !is_private(&state.db, &scope).await {
        return StatusCode::NO_CONTENT;
    }
    if crate::api_keys::from_headers(&headers).is_some()
        && crate::api_keys::check(&state.db, &headers, crate::api_keys::STATUS).await
    {
        return StatusCode::OK;
    }
    if let Some((_, key)) = secrets(&state.db, &scope).await {
        if !body.token.is_empty() && same(&sign(&key), &body.token) {
            return StatusCode::OK;
        }
    }
    if signed_in(&state.db, &body.session).await {
        return StatusCode::OK;
    }
    StatusCode::UNAUTHORIZED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_gives_a_new_token() {
        assert_eq!(sign("one"), sign("one"));
        assert_ne!(sign("one"), sign("two"));
        assert_eq!(sign("one").len(), 64);
    }

    #[test]
    fn compares_without_shortcuts() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "abcd"));
    }
}
