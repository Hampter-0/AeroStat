use std::time::Duration;

use sqlx::PgPool;

use crate::db;
use crate::notifications;
use crate::services::checker::{
    certificate_expiry, check_service, CheckableService, CHECK_COLUMNS,
};

/// The shortest wait between two rounds, so many services don't mean many
/// queries a second.
const MIN_WAIT: Duration = Duration::from_secs(5);
/// The longest wait when nothing is due soon, so a quiet install barely asks
/// the database anything.
const MAX_WAIT: Duration = Duration::from_secs(60);

/// Wakes the loop right away, after a service is added, changed or checked by
/// hand.
static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub fn wake() {
    WAKE.notify_one();
}
/// Certificates change rarely, so their expiry date is read at most this often.
const CERTIFICATE_HOURS: i64 = 6;

/// Sent with every check. Firewalls such as Cloudflare often refuse requests
/// without a user agent, which would show a healthy site as down.
pub const USER_AGENT: &str = concat!(
    "AeroStatus/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Hampter-0/AeroStatus)"
);

/// One loop for all services: it claims the services whose `next_check_at`
/// has passed, checks them, and sleeps until the next one is due. Services
/// added or edited in the panel wake it, no restart needed.
pub fn spawn_all(pool: PgPool) {
    tokio::spawn(async move {
        let client = match crate::services::address_guard::http_client(USER_AGENT) {
            Ok(client) => client,
            Err(e) => {
                tracing::error!("Could not set up the HTTP client, checks are not running: {e}");
                return;
            }
        };
        loop {
            match claim_due(&pool).await {
                Ok(services) => {
                    for service in services {
                        tokio::spawn(run_check(pool.clone(), client.clone(), service));
                    }
                }
                Err(e) => tracing::error!("Could not load services to check: {e}"),
            }
            let wait = until_next_due(&pool).await;
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = WAKE.notified() => {}
            }
        }
    });
}

/// How long to sleep: until the next service is due, between MIN_WAIT and
/// MAX_WAIT.
async fn until_next_due(pool: &PgPool) -> Duration {
    let next: Result<Option<f64>, sqlx::Error> = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM MIN(next_check_at) - now())::float8 FROM services WHERE paused_at IS NULL",
    )
    .fetch_one(pool)
    .await;
    match next {
        Ok(Some(seconds)) => Duration::from_secs_f64(seconds.max(0.0)).clamp(MIN_WAIT, MAX_WAIT),
        Ok(None) => MAX_WAIT,
        Err(_) => MIN_WAIT,
    }
}

/// Moves `next_check_at` forward in the same statement that selects the
/// services, so a slow check is never started twice. Paused services wait.
async fn claim_due(pool: &PgPool) -> anyhow::Result<Vec<CheckableService>> {
    let query = format!(
        r#"
        UPDATE services
        SET next_check_at = now() + make_interval(secs => GREATEST(check_interval_seconds, 1))
        WHERE next_check_at <= now() AND paused_at IS NULL AND check_type <> 'alert'
        RETURNING {CHECK_COLUMNS}
        "#
    );
    let services = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .fetch_all(pool)
        .await?;
    Ok(services)
}

/// After a failed check that doesn't count as down yet, the next check comes
/// after the retry interval instead of the normal one.
async fn retry_soon(pool: &PgPool, service: &CheckableService) {
    let Some(retry) = service.retry_interval_seconds else {
        return;
    };
    let needed = match service.down_after_checks {
        Some(count) => count as i64,
        None => crate::site_settings::down_after_checks(pool).await,
    }
    .max(1);
    let recent: Vec<String> = sqlx::query_scalar(
        "SELECT status FROM metrics WHERE service_id = $1 ORDER BY checked_at DESC LIMIT $2",
    )
    .bind(&service.id)
    .bind(needed)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let failed_in_a_row = recent
        .iter()
        .take_while(|status| *status == "offline")
        .count() as i64;
    if failed_in_a_row == 0 || failed_in_a_row >= needed {
        return;
    }
    let moved = sqlx::query(
        "UPDATE services SET next_check_at = LEAST(next_check_at, now() + make_interval(secs => $2)) WHERE id = $1",
    )
    .bind(&service.id)
    .bind(retry as f64)
    .execute(pool)
    .await;
    match moved {
        Ok(_) => wake(),
        Err(e) => tracing::warn!("Could not plan the retry for {}: {e}", service.id),
    }
}

/// A heartbeat check that isn't late yet is looked at again right when it
/// would be.
async fn wait_for_heartbeat(pool: &PgPool, service: &CheckableService) {
    let Some(deadline) = crate::services::checker::push_deadline(service) else {
        return;
    };
    let moved = sqlx::query("UPDATE services SET next_check_at = $2 WHERE id = $1")
        .bind(&service.id)
        .bind(deadline)
        .execute(pool)
        .await;
    if let Err(e) = moved {
        tracing::warn!("Could not plan the heartbeat check for {}: {e}", service.id);
    }
}

async fn run_check(pool: PgPool, client: reqwest::Client, service: CheckableService) {
    let Some(result) = check_service(&client, &service).await else {
        if service.check_type == "push" {
            wait_for_heartbeat(&pool, &service).await;
        } else {
            tracing::info!("Checked {} -> still starting, no result yet", service.id);
        }
        return;
    };

    if let Err(e) = db::record(&pool, &result).await {
        tracing::warn!(
            "Could not record check for {} (deleted meanwhile?): {e}",
            result.service_id
        );
        return;
    }

    tracing::info!(
        "Checked {} -> {} ({}ms)",
        service.id,
        result.status,
        result.response_time_ms
    );

    if result.status == "offline" {
        retry_soon(&pool, &service).await;
    }
    notifications::after_check(&pool, &service.id).await;
    super::slow_checker::after_check(&pool, &service.id).await;
    super::server_stats::after_check(&pool, &result).await;

    if certificate_due(&service) {
        check_certificate(&pool, &service).await;
    }
}

fn certificate_due(service: &CheckableService) -> bool {
    let https = service.check_type == "http" && service.url.to_lowercase().starts_with("https://");
    let stale = match service.cert_checked_at {
        Some(at) => chrono::Utc::now() - at >= chrono::Duration::hours(CERTIFICATE_HOURS),
        None => true,
    };
    https && service.cert_warn_days.is_some() && stale
}

/// Saves when the certificate runs out and warns once per certificate when
/// that is within the chosen number of days. A renewed certificate has a new
/// date, so it can warn again later.
async fn check_certificate(pool: &PgPool, service: &CheckableService) {
    let expires = match certificate_expiry(&service.url).await {
        Ok(expires) => Some(expires),
        Err(e) => {
            tracing::debug!("Could not read the certificate of {}: {e}", service.id);
            None
        }
    };
    let saved = sqlx::query("UPDATE services SET cert_expires_at = COALESCE($1, cert_expires_at), cert_checked_at = now() WHERE id = $2")
        .bind(expires)
        .bind(&service.id)
        .execute(pool)
        .await;
    if let Err(e) = saved {
        tracing::warn!("Could not save the certificate date of {}: {e}", service.id);
        return;
    }
    let (Some(expires), Some(days)) = (expires, service.cert_warn_days) else {
        return;
    };
    if expires - chrono::Utc::now() > chrono::Duration::days(days as i64) {
        return;
    }
    let claimed = sqlx::query(
        "UPDATE services SET cert_warned_for = $1 WHERE id = $2 AND cert_warned_for IS DISTINCT FROM $1",
    )
    .bind(expires)
    .bind(&service.id)
    .execute(pool)
    .await;
    if let Ok(result) = claimed {
        if result.rows_affected() == 1 {
            notifications::notify(
                pool,
                notifications::Event::CertificateExpiring {
                    service_id: service.id.clone(),
                    expires_at: expires,
                },
            );
        }
    }
}
