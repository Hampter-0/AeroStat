use sqlx::PgPool;

/// Rows per statement. Small batches keep each transaction short, so checks
/// that save their result never wait long on the cleanup.
const BATCH: i64 = 5000;

/// Runs `sql` with `days` until it touches no more rows, and returns how many
/// it touched in total.
async fn in_batches(pool: &PgPool, sql: &str, days: i32) -> anyhow::Result<u64> {
    let mut total = 0;
    loop {
        let touched = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(days)
            .bind(BATCH)
            .execute(pool)
            .await?
            .rows_affected();
        total += touched;
        if touched < BATCH as u64 {
            return Ok(total);
        }
        tokio::task::yield_now().await;
    }
}

/// Deletes metrics older than `retention_days`. Returns the number of deleted rows.
pub async fn cleanup_old_metrics(pool: &PgPool, retention_days: i32) -> anyhow::Result<u64> {
    in_batches(
        pool,
        "DELETE FROM metrics WHERE id IN (SELECT id FROM metrics WHERE checked_at < now() - make_interval(days => $1) LIMIT $2)",
        retention_days,
    )
    .await
}

/// Removes the details (status code, error, headers) of checks older than
/// `days`. The checks themselves stay. Returns the number of checks changed.
pub async fn clear_old_details(pool: &PgPool, days: i32) -> anyhow::Result<u64> {
    in_batches(
        pool,
        "UPDATE metrics SET details = NULL WHERE id IN (SELECT id FROM metrics WHERE details IS NOT NULL AND checked_at < now() - make_interval(days => $1) LIMIT $2)",
        days,
    )
    .await
}
