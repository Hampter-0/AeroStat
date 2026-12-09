//! System → API keys: keys for reading /metrics.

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
        SELECT k.id, k.name, k.prefix, k.expires_at, k.last_used_at, u.username AS created_by,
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
    let key = api_keys::new_key();
    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO api_keys (name, prefix, key_hash, expires_at, created_by) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(&name)
    .bind(api_keys::shown_prefix(&key))
    .bind(crate::auth::hash_token(&key))
    .bind(expires_at)
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    activity::record(
        &state.db,
        &user,
        "system",
        "created API key",
        Some(id.to_string()),
        &name,
        Some(json!({ "expires_at": expires_at })),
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
