//! What incidents and maintenance have in common: a title, a list of
//! services and a timeline of updates.

use serde_json::Value;
use sqlx::PgPool;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::state::AppState;

pub struct Kind {
    pub permission: &'static str,
    /// The table with the updates, and its column with the id of the parent.
    pub updates: &'static str,
    pub parent: &'static str,
}

pub const INCIDENT: Kind = Kind {
    permission: "incidents",
    updates: "incident_updates",
    parent: "incident_id",
};

pub const MAINTENANCE: Kind = Kind {
    permission: "maintenance",
    updates: "maintenance_updates",
    parent: "maintenance_id",
};

pub fn clean_title(title: &str) -> Result<String, ApiError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "Title must be 1-200 characters".into(),
        ));
    }
    Ok(title.to_string())
}

pub fn clean_message(message: &str) -> Result<String, ApiError> {
    let message = message.trim();
    if message.is_empty() {
        return Err(ApiError::BadRequest("Message can't be empty".into()));
    }
    Ok(message.to_string())
}

/// Without spaces around it, and None when nothing is left.
pub fn clean_optional(text: Option<String>) -> Option<String> {
    text.map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn check_status(known: &[&str], status: &str) -> Result<(), ApiError> {
    if known.contains(&status) {
        return Ok(());
    }
    Err(ApiError::BadRequest(format!("Unknown status: {status}")))
}

pub async fn check_services(db: &PgPool, ids: &[String]) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Err(ApiError::BadRequest(
            "Pick at least one affected service".into(),
        ));
    }
    let (known,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM services WHERE id = ANY($1)")
        .bind(ids)
        .fetch_one(db)
        .await?;
    if known as usize != ids.len() {
        return Err(ApiError::BadRequest(
            "One or more services don't exist".into(),
        ));
    }
    Ok(())
}

pub async fn log(
    state: &AppState,
    user: &CurrentUser,
    kind: &Kind,
    action: &str,
    id: Option<i64>,
    title: &str,
    details: Option<Value>,
) {
    activity::record(
        &state.db,
        user,
        kind.permission,
        action,
        id.map(|id| id.to_string()),
        title,
        details,
    )
    .await;
}

pub async fn snapshot(state: &AppState, table: &str, id: i64) -> Option<Value> {
    activity::snapshot(&state.db, table, &id.to_string()).await
}

/// Removes one update and returns what it was, for the activity log.
pub async fn remove_update(
    state: &AppState,
    kind: &Kind,
    id: i64,
    update_id: i64,
) -> Result<Option<Value>, ApiError> {
    let before = snapshot(state, kind.updates, update_id).await;
    let query = format!(
        "DELETE FROM {} WHERE id = $1 AND {} = $2",
        kind.updates, kind.parent
    );
    let deleted = sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(update_id)
        .bind(id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(activity::deleted(before))
}
