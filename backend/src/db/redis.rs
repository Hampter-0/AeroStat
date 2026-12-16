use deadpool_redis::redis::AsyncCommands;
use deadpool_redis::{Config, Pool, PoolConfig, Runtime};

const DAILY_STATUS_TTL_SECONDS: u64 = 62 * 24 * 60 * 60;

/// Creates a Redis connection pool from a connection URL like
/// "redis://localhost:6379".
pub fn connect(redis_url: &str) -> anyhow::Result<Pool> {
    let mut config = Config::from_url(redis_url);
    // Without a wait limit a request waits forever when every connection is
    // busy. With one it fails after a few seconds and the page falls back.
    let mut pool_config = PoolConfig::default();
    pool_config.timeouts.wait = Some(std::time::Duration::from_secs(5));
    config.pool = Some(pool_config);
    let pool = config.create_pool(Some(Runtime::Tokio1))?;
    Ok(pool)
}

fn daily_status_key(service_id: &str, date: &str) -> String {
    format!("uptime:{service_id}:{date}")
}

/// Stores one day's rollup status for a service. Key format:
/// uptime:<service_id>:<date>  →  "<status>:<downtime_minutes>:<avg_response_ms>",
/// where status is "online" | "degraded" | "offline" and the average is empty
/// when no check was up. Values from before 0.27.3 have no average.
pub async fn set_daily_status(
    pool: &Pool,
    service_id: &str,
    date: &str,
    status: &str,
) -> anyhow::Result<()> {
    let mut conn = pool.get().await?;
    let key = daily_status_key(service_id, date);
    conn.set_ex::<_, _, ()>(key, status, DAILY_STATUS_TTL_SECONDS)
        .await?;
    Ok(())
}

pub async fn get_daily_statuses(
    pool: &Pool,
    service_id: &str,
    dates: &[String],
) -> anyhow::Result<Vec<Option<String>>> {
    let mut conn = pool.get().await?;
    let keys: Vec<String> = dates
        .iter()
        .map(|date| daily_status_key(service_id, date))
        .collect();
    let values: Vec<Option<String>> = deadpool_redis::redis::cmd("MGET")
        .arg(&keys)
        .query_async(&mut conn)
        .await?;
    Ok(values)
}

/// Removes every cached day of a service, after the service is deleted.
pub async fn delete_daily_statuses(pool: &Pool, service_id: &str) -> anyhow::Result<()> {
    delete_matching(pool, &format!("uptime:{service_id}:*")).await?;
    Ok(())
}

/// Deletes the keys matching a pattern with SCAN, never KEYS or FLUSHALL, so
/// Redis keeps serving and other data in it stays. Returns how many went.
pub async fn delete_matching(pool: &Pool, pattern: &str) -> anyhow::Result<usize> {
    let mut conn = pool.get().await?;
    let mut cursor: u64 = 0;
    let mut removed = 0;
    loop {
        let (next, keys): (u64, Vec<String>) = deadpool_redis::redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(pattern)
            .arg("COUNT")
            .arg(500)
            .query_async(&mut conn)
            .await?;
        if !keys.is_empty() {
            removed += keys.len();
            conn.del::<_, ()>(keys).await?;
        }
        if next == 0 {
            return Ok(removed);
        }
        cursor = next;
    }
}

/// Drops the cached uptime days and response times. The caller rebuilds the
/// days, response times fill in again on the next request.
pub async fn clear_cache(pool: &Pool) -> anyhow::Result<usize> {
    Ok(delete_matching(pool, "uptime:*").await?
        + delete_matching(pool, "uptime-stats:*").await?
        + delete_matching(pool, "uptime-summary").await?
        + delete_matching(pool, "response-times:*").await?)
}
