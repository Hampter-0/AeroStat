use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::live::{self, Live};
use crate::models::CheckResult;

/// Saves a check and tells open pages about it, with an extra `status`
/// event when the service's status changed.
pub async fn record(pool: &PgPool, result: &CheckResult) -> anyhow::Result<()> {
    // Every part of the statement sees the table from before the insert, so
    // `previous` is the check before this one.
    let (previous, at, on_page): (Option<String>, DateTime<Utc>, bool) =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            r#"
        WITH previous AS (
            SELECT status FROM metrics WHERE service_id = $1 ORDER BY checked_at DESC LIMIT 1
        ), inserted AS (
            INSERT INTO metrics (service_id, status, response_time, status_code, error, details)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING checked_at
        )
        SELECT (SELECT status FROM previous), (SELECT checked_at FROM inserted),
            EXISTS (SELECT 1 FROM services s WHERE s.id = $1 AND {})
        "#,
            crate::subscribers::ON_PAGE
        )))
        .bind(&result.service_id)
        .bind(&result.status)
        .bind(result.response_time_ms)
        .bind(result.status_code)
        .bind(&result.error)
        .bind(&result.details)
        .fetch_one(pool)
        .await?;

    let pages = crate::status_pages::pages_with(pool, &result.service_id).await;
    live::publish(Live::Check {
        service_id: result.service_id.clone(),
        on_page,
        pages,
        at,
    });
    if previous.as_deref() != Some(result.status.as_str()) {
        live::publish(Live::Status);
    }
    Ok(())
}
