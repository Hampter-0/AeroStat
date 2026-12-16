//! System → API keys: keys for /metrics and the status API.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::activity;
use crate::api_keys;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize, sqlx::FromRow)]
pub struct KeyRow {
    id: i64,
    name: String,
    prefix: String,
    scopes: Vec<String>,
    expires_at: Option<DateTime<Utc>>,
    last_used_at: Option<DateTime<Utc>>,
    created_by: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<KeyRow>>, ApiError> {
    user.require("system.api_keys")?;
    let rows: Vec<KeyRow> = sqlx::query_as(
        r#"
        SELECT k.id, k.name, k.prefix, k.scopes, k.expires_at, k.last_used_at, u.username AS created_by,
               k.created_at
        FROM api_keys k LEFT JOIN users u ON u.id = k.created_by
        ORDER BY k.created_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct NewKey {
    name: String,
    /// Days until it stops working. None never expires.
    expires_days: Option<i64>,
    /// What the key may read, from `api_keys::SCOPES`.
    #[serde(default)]
    scopes: Vec<String>,
}

/// The scopes in a fixed order without repeats, or an error when one is
/// unknown or none is picked.
fn clean_scopes(scopes: &[String]) -> Result<Vec<String>, ApiError> {
    if let Some(unknown) = scopes
        .iter()
        .find(|scope| !api_keys::SCOPES.contains(&scope.as_str()))
    {
        return Err(ApiError::BadRequest(format!("Unknown scope '{unknown}'")));
    }
    let picked: Vec<String> = api_keys::SCOPES
        .iter()
        .filter(|scope| scopes.iter().any(|s| s == *scope))
        .map(|scope| scope.to_string())
        .collect();
    if picked.is_empty() {
        return Err(ApiError::BadRequest("Pick what the key may read".into()));
    }
    Ok(picked)
}

#[derive(Serialize)]
pub struct CreatedKey {
    id: i64,
    /// Shown once. Only its hash is saved.
    key: String,
}

pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<NewKey>,
) -> Result<(StatusCode, Json<CreatedKey>), ApiError> {
    user.require("system.api_keys")?;
    let name = body.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::BadRequest("Name must be 1-100 characters".into()));
    }
    let expires_at = match body.expires_days {
        None => None,
        Some(days) if (1..=3650).contains(&days) => Some(Utc::now() + Duration::days(days)),
        Some(_) => {
            return Err(ApiError::BadRequest(
                "A key can last between 1 and 3650 days".into(),
            ))
        }
    };
    let scopes = clean_scopes(&body.scopes)?;
    let key = api_keys::new_key();
    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO api_keys (name, prefix, key_hash, expires_at, created_by, scopes) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(&name)
    .bind(api_keys::shown_prefix(&key))
    .bind(crate::auth::hash_token(&key))
    .bind(expires_at)
    .bind(user.id)
    .bind(&scopes)
    .fetch_one(&state.db)
    .await?;
    activity::record(
        &state.db,
        &user,
        "system",
        "created API key",
        Some(id.to_string()),
        &name,
        Some(json!({ "expires_at": expires_at, "scopes": scopes })),
    )
    .await;
    Ok((StatusCode::CREATED, Json(CreatedKey { id, key })))
}

pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("system.api_keys")?;
    let name: Option<(String,)> =
        sqlx::query_as("DELETE FROM api_keys WHERE id = $1 RETURNING name")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let Some((name,)) = name else {
        return Err(ApiError::NotFound);
    };
    activity::record(
        &state.db,
        &user,
        "system",
        "revoked API key",
        Some(id.to_string()),
        &name,
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(scopes: &[&str]) -> Vec<String> {
        scopes.iter().map(|scope| scope.to_string()).collect()
    }

    #[test]
    fn scopes_are_sorted_and_checked() {
        assert_eq!(
            clean_scopes(&owned(&["status", "metrics", "status"])).unwrap(),
            owned(&["metrics", "status"])
        );
        assert!(clean_scopes(&[]).is_err());
        assert!(clean_scopes(&owned(&["admin"])).is_err());
    }
}
