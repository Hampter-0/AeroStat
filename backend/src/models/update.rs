use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct StatusUpdate {
    pub id: i64,
    pub status: String,
    pub message: String,
    pub created_at: DateTime<Utc>,
    /// Names of the services the incident or maintenance covered when this
    /// update was posted. Only filled in on the public detail pages.
    #[sqlx(default)]
    pub services: Vec<String>,
}
