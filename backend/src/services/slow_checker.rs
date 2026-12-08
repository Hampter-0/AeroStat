//! Warns when services answer slowly. Every service can have its own limit
//! in milliseconds. A service counts as slow when enough of its last checks
//! were above that limit (3 of the last 5 by default, so one hiccup stays
//! quiet). Services without a limit never get a slow warning. Services that
//! turn slow at the same moment share one message.

use std::time::Duration;

use sqlx::PgPool;

use crate::notifications::{self, Event, SlowService};
use crate::site_settings;

const EVERY: Duration = Duration::from_secs(60);

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    slow_since: Option<chrono::DateTime<chrono::Utc>>,
    slow_above_ms: Option<i32>,
    times: Option<Vec<i32>>,
    statuses: Option<Vec<String>>,
    in_maintenance: bool,
}

pub fn spawn(db: PgPool) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        loop {
            if let Err(e) = run(&db).await {
                tracing::error!("Slow response check failed: {e}");
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

fn median(values: &[i32]) -> i32 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) / 2
    } else {
        sorted[middle]
    }
}

/// The time shown in the message: the median of the checks that were above
/// the limit, so it matches the reason for the warning.
fn slow_time(times: &[i32], limit: i32) -> Option<i32> {
    let slow: Vec<i32> = times.iter().copied().filter(|ms| *ms > limit).collect();
    if slow.is_empty() {
        None
    } else {
        Some(median(&slow))
    }
}

pub async fn run(db: &PgPool) -> anyhow::Result<()> {
    let (needed, window) = site_settings::slow_rule(db).await;

    let rows: Vec<Row> = sqlx::query_as(
        r#"
        SELECT s.id, s.slow_since, s.slow_above_ms, r.times, r.statuses,
            EXISTS (
                SELECT 1 FROM maintenance m WHERE s.id = ANY(m.affected_services) AND m.status = 'in_progress'
            ) AS in_maintenance
        FROM services s
        CROSS JOIN LATERAL (
            SELECT array_agg(response_time ORDER BY checked_at DESC) AS times,
                   array_agg(status ORDER BY checked_at DESC) AS statuses
            FROM (
                SELECT response_time, status, checked_at FROM metrics
                WHERE service_id = s.id
                  AND checked_at >= now() - make_interval(secs => s.check_interval_seconds * $1 * 2 + 120)
                ORDER BY checked_at DESC
                LIMIT $1
            ) recent
        ) r
        WHERE s.slow_above_ms IS NOT NULL OR s.slow_since IS NOT NULL
        "#,
    )
    .bind(window as i32)
    .fetch_all(db)
    .await?;

    let mut slow: Vec<SlowService> = Vec::new();
    let mut normal: Vec<String> = Vec::new();
    let mut quiet: Vec<String> = Vec::new();

    for row in rows {
        let Some(limit) = row.slow_above_ms else {
            // The limit was removed while the service was slow.
            quiet.push(row.id);
            continue;
        };
        let (Some(times), Some(statuses)) = (row.times, row.statuses) else {
            continue;
        };
        // Only a full window of checks that were all up says anything about speed.
        if times.len() < window as usize || statuses.iter().any(|status| status != "online") {
            continue;
        }

        let slow_count = times.iter().filter(|ms| **ms > limit).count() as i64;
        let shown = slow_time(&times, limit).unwrap_or_else(|| median(&times));

        if row.slow_since.is_none() {
            if slow_count >= needed && !row.in_maintenance {
                slow.push(SlowService {
                    id: row.id,
                    ms: shown,
                    limit_ms: limit,
                });
            }
        } else if slow_count < needed {
            normal.push(row.id);
        } else {
            sqlx::query("UPDATE services SET slow_ms = $2, slow_limit_ms = $3 WHERE id = $1")
                .bind(&row.id)
                .bind(shown)
                .bind(limit)
                .execute(db)
                .await?;
        }
    }

    for service in &slow {
        sqlx::query("UPDATE services SET slow_since = now(), slow_ms = $2, slow_limit_ms = $3 WHERE id = $1")
            .bind(&service.id)
            .bind(service.ms)
            .bind(service.limit_ms)
            .execute(db)
            .await?;
        sqlx::query("INSERT INTO slow_periods (service_id, started_at) VALUES ($1, now())")
            .bind(&service.id)
            .execute(db)
            .await?;
    }
    let cleared: Vec<String> = normal.iter().chain(quiet.iter()).cloned().collect();
    if !cleared.is_empty() {
        sqlx::query("UPDATE services SET slow_since = NULL, slow_ms = NULL, slow_limit_ms = NULL WHERE id = ANY($1)")
            .bind(&cleared)
            .execute(db)
            .await?;
        sqlx::query("UPDATE slow_periods SET ended_at = now() WHERE ended_at IS NULL AND service_id = ANY($1)")
            .bind(&cleared)
            .execute(db)
            .await?;
    }

    if !slow.is_empty() {
        tracing::info!("{} service(s) answer slowly", slow.len());
        notifications::notify(db, Event::ResponseSlow { services: slow });
    }
    if !normal.is_empty() {
        notifications::notify(db, Event::ResponseNormal { services: normal });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::slow_time;

    #[test]
    fn shows_the_slow_checks_only() {
        assert_eq!(slow_time(&[108, 108, 400, 108, 420], 300), Some(410));
        assert_eq!(slow_time(&[100, 120], 300), None);
    }
}
