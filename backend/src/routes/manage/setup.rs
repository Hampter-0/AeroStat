//! The first start. While no account exists, a one-time code in the logs
//! lets whoever runs the server create the owner account in the browser.

use std::sync::Mutex;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::activity;
use crate::auth;
use crate::error::ApiError;
use crate::login_guard;
use crate::state::AppState;

static CODE: Mutex<Option<String>> = Mutex::new(None);

/// No 0/O or 1/I, so the code is easy to copy from a terminal.
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

fn new_code() -> String {
    let mut bytes = [0u8; 12];
    rand::fill(&mut bytes[..]);
    let letters: Vec<char> = bytes
        .iter()
        .map(|byte| ALPHABET[(*byte as usize) % ALPHABET.len()] as char)
        .collect();
    letters
        .chunks(4)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

fn clean(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Compares hashes, so the time taken says nothing about the code.
fn code_matches(given: &str) -> bool {
    let saved = CODE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(saved) = saved else {
        return false;
    };
    let given = Sha256::digest(clean(given).as_bytes());
    let saved = Sha256::digest(clean(&saved).as_bytes());
    given == saved
}

async fn has_users(db: &sqlx::PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(db)
        .await
}

/// Makes a code and prints it when the install has no account yet.
pub async fn init(db: &sqlx::PgPool) -> anyhow::Result<()> {
    if has_users(db).await? {
        return Ok(());
    }
    let code = new_code();
    *CODE.lock().unwrap_or_else(|e| e.into_inner()) = Some(code.clone());
    let line = "=".repeat(60);
    println!();
    println!("{line}");
    println!("  Welcome to AeroStatus. Open the status page in your browser");
    println!("  and go to /manage to set it up. It asks for this code:");
    println!();
    println!("      {code}");
    println!();
    println!("  The code changes every time AeroStatus starts, until the");
    println!("  first account exists.");
    println!("{line}");
    println!();
    tracing::warn!("Setup code: {code}");
    Ok(())
}

#[derive(Serialize)]
pub struct SetupState {
    needed: bool,
}

pub async fn status(State(state): State<AppState>) -> Result<Json<SetupState>, ApiError> {
    let waiting = CODE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    let needed = waiting && !has_users(&state.db).await?;
    Ok(Json(SetupState { needed }))
}

#[derive(Deserialize)]
pub struct CodeBody {
    code: String,
}

#[derive(Deserialize)]
pub struct AccountBody {
    code: String,
    username: String,
    email: Option<String>,
    password: String,
}

fn closed() -> ApiError {
    ApiError::BadRequest("This install is already set up. Sign in instead.".into())
}

/// Counts a try like a sign-in, so the code can't be guessed.
async fn check_code(state: &AppState, headers: &HeaderMap, code: &str) -> Result<(), ApiError> {
    let ip = login_guard::client_ip(headers);
    login_guard::reserve(&state.redis, &state.login_limits, &ip, None).await?;
    if !code_matches(code) {
        if CODE.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            return Err(closed());
        }
        return Err(ApiError::BadRequest(
            "That code is not right. Copy it from the AeroStatus logs.".into(),
        ));
    }
    login_guard::release_ip(&state.redis, &ip).await;
    Ok(())
}

/// Step one of the wizard checks the code before asking for an account.
pub async fn check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CodeBody>,
) -> Result<axum::http::StatusCode, ApiError> {
    if has_users(&state.db).await? {
        return Err(closed());
    }
    check_code(&state, &headers, &body.code).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// Creates the owner and signs them in. Works once.
pub async fn create_owner(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AccountBody>,
) -> Result<Json<super::session::LoginResponse>, ApiError> {
    check_code(&state, &headers, &body.code).await?;
    let username = body.username.trim().to_lowercase();
    super::users::validate_username(&username)?;
    super::users::validate_password(&body.password)?;
    let email = super::profile::clean_email(body.email)?;
    let password_hash = auth::hash_password(body.password).await?;

    let mut tx = state.db.begin().await?;
    // Two browsers sending this at once still make one owner.
    sqlx::query("SELECT pg_advisory_xact_lock(7461001)")
        .execute(&mut *tx)
        .await?;
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&mut *tx)
        .await?;
    if taken {
        return Err(closed());
    }
    let id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO users (username, password_hash, email, owner, super_user, email_events)
        VALUES ($1, $2, $3, true, true, ARRAY['admin_update_available'])
        RETURNING id
        "#,
    )
    .bind(&username)
    .bind(&password_hash)
    .bind(&email)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    *CODE.lock().unwrap_or_else(|e| e.into_inner()) = None;

    let ip = login_guard::client_ip(&headers);
    activity::record_account(
        &state.db,
        Some(id),
        &username,
        "set up AeroStatus",
        &ip,
        None,
    )
    .await;
    tracing::info!("Setup finished, the owner account {username} exists");
    super::session::start_session(&state, id, &headers, &ip, None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_three_groups_of_four() {
        let code = new_code();
        assert_eq!(code.len(), 14);
        assert_eq!(code.split('-').count(), 3);
        assert!(code
            .chars()
            .all(|c| c == '-' || ALPHABET.contains(&(c as u8))));
    }

    #[test]
    fn spaces_and_case_do_not_matter() {
        assert_eq!(clean(" abcd-efgh jkmn "), "ABCDEFGHJKMN");
    }
}
