use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Maintenance {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub affected_services: Option<Vec<String>>,
    pub scheduled_start: DateTime<Utc>,
    pub scheduled_end: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    /// "weekly", "monthly" or "cron" when the window comes back.
    pub repeat_kind: Option<String>,
    pub repeat_cron: Option<String>,
    pub repeat_timezone: Option<String>,
}
