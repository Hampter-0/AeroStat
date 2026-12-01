//! The delivery log: every message sent to Discord, Slack, the webhook or by
//! email, with what was sent, so a failed one can be sent again.

use serde_json::Value;
use sqlx::PgPool;

pub const CHANNELS: [&str; 4] = ["discord", "slack", "webhook", "email"];
pub const KEEP_DAYS: i32 = 30;

pub struct Delivery<'a> {
    pub channel: &'static str,
    pub kind: &'a str,
    pub title: &'a str,
    /// Who it went to: an email address, or "Discord", "Slack" or the
    /// webhook's host. Never a full webhook URL, since that works as a password.
    pub target: String,
    pub payload: Value,
}

/// Saves how a send went. Never fails the send itself.
pub async fn record(
    db: &PgPool,
    delivery: Delivery<'_>,
    result: &anyhow::Result<()>,
    retry_of: Option<i64>,
) {
    let error = result
        .as_ref()
        .err()
        .map(|e| format!("{e:#}").chars().take(1000).collect::<String>());
    let saved = sqlx::query(
        "INSERT INTO deliveries (channel, kind, title, target, ok, error, payload, retry_of) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(delivery.channel)
    .bind(delivery.kind)
    .bind(delivery.title.chars().take(300).collect::<String>())
    .bind(&delivery.target)
    .bind(result.is_ok())
    .bind(&error)
    .bind(&delivery.payload)
    .bind(retry_of)
    .execute(db)
    .await;
    if let Err(e) = saved {
        tracing::warn!("Could not save a delivery: {e}");
    }
}

pub async fn cleanup(db: &PgPool) -> anyhow::Result<u64> {
    let result =
        sqlx::query("DELETE FROM deliveries WHERE created_at < now() - make_interval(days => $1)")
            .bind(KEEP_DAYS)
            .execute(db)
            .await?;
    Ok(result.rows_affected())
}

/// The webhook's host, to show where it went without the secret path.
pub fn host_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_else(|| "webhook".to_string())
}
