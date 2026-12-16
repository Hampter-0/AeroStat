use sqlx::migrate::Migrator;
use sqlx::postgres::{PgPool, PgPoolOptions};

/// The migrations built into this binary.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Connections when `DATABASE_MAX_CONNECTIONS` is not set. Checks, page
/// loads and live updates all share the pool, and Postgres allows 100.
const DEFAULT_MAX_CONNECTIONS: u32 = 20;

fn max_connections() -> u32 {
    std::env::var("DATABASE_MAX_CONNECTIONS")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .filter(|count| (2..=200).contains(count))
        .unwrap_or(DEFAULT_MAX_CONNECTIONS)
}

/// Opens a connection pool. Does not run migrations, call `migrate`
/// separately once you have a pool.
pub async fn connect(database_url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(max_connections())
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(database_url)
        .await?;

    Ok(pool)
}

/// Runs all pending migrations from `backend/migrations`.
pub async fn migrate(pool: &PgPool) -> anyhow::Result<()> {
    MIGRATOR.run(pool).await?;
    Ok(())
}
