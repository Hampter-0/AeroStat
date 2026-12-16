//! Messages when planned maintenance starts and ends.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct MaintenanceRow {
    pub(super) id: i64,
    pub(super) title: String,
    pub(super) scheduled_start: DateTime<Utc>,
    pub(super) scheduled_end: DateTime<Utc>,
    pub(super) affected_services: Option<Vec<String>>,
}

/// Sends "started" and "completed" when a maintenance window begins or ends.
/// Windows that passed more than ten minutes ago are marked without a message,
/// so a restart after downtime doesn't flood the channel.
pub fn spawn_maintenance_watcher(db: PgPool) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = check_maintenance(&db).await {
                tracing::warn!("Maintenance notifications failed: {e}");
            }
            if let Err(e) = plan_next_windows(&db).await {
                tracing::warn!("Planning recurring maintenance failed: {e}");
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

pub(super) async fn check_maintenance(db: &PgPool) -> anyhow::Result<()> {
    let started: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET start_notified = true
        WHERE NOT start_notified AND status <> 'cancelled' AND scheduled_start <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(db)
    .await?;
    let mut changed = !started.is_empty();
    for row in started {
        let fresh = Utc::now() - row.scheduled_start < chrono::Duration::minutes(10);
        if fresh && row.scheduled_end > Utc::now() {
            notify(
                db,
                Event::MaintenanceStarted {
                    id: row.id,
                    title: row.title,
                    end: row.scheduled_end,
                    services: row.affected_services.unwrap_or_default(),
                },
            );
        }
    }

    let ended: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET end_notified = true
        WHERE NOT end_notified AND status <> 'cancelled' AND scheduled_end <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(db)
    .await?;
    changed = changed || !ended.is_empty();
    for row in ended {
        if Utc::now() - row.scheduled_end < chrono::Duration::minutes(10) {
            notify(
                db,
                Event::MaintenanceCompleted {
                    id: row.id,
                    title: row.title,
                    services: row.affected_services.unwrap_or_default(),
                },
            );
        }
    }
    if changed {
        crate::live::publish(crate::live::Live::Status);
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct RepeatRow {
    id: i64,
    title: String,
    description: Option<String>,
    affected_services: Option<Vec<String>>,
    scheduled_start: DateTime<Utc>,
    scheduled_end: DateTime<Utc>,
    repeat_kind: String,
    repeat_cron: Option<String>,
    repeat_timezone: Option<String>,
}

/// Makes the next window of each recurring maintenance whose window is over.
/// The repeat rule moves to the new window, so each series has one.
pub(super) async fn plan_next_windows(db: &PgPool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let due: Vec<RepeatRow> = sqlx::query_as(
        r#"
        SELECT id, title, description, affected_services, scheduled_start, scheduled_end,
            repeat_kind, repeat_cron, repeat_timezone
        FROM maintenance
        WHERE repeat_kind IS NOT NULL AND scheduled_end <= now()
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut planned = Vec::new();
    for row in due {
        let tz: chrono_tz::Tz = row
            .repeat_timezone
            .as_deref()
            .and_then(|name| name.parse().ok())
            .unwrap_or(chrono_tz::Tz::UTC);
        sqlx::query("UPDATE maintenance SET repeat_kind = NULL, repeat_cron = NULL, repeat_timezone = NULL WHERE id = $1")
            .bind(row.id)
            .execute(&mut *tx)
            .await?;
        let Some(start) = crate::services::maintenance_repeat::next_start(
            &row.repeat_kind,
            row.repeat_cron.as_deref(),
            tz,
            row.scheduled_start,
            Utc::now(),
        ) else {
            tracing::warn!(
                "Recurring maintenance {} has no next time, it stops",
                row.id
            );
            continue;
        };
        let end = start + (row.scheduled_end - row.scheduled_start);
        let (id,): (i64,) = sqlx::query_as(
            r#"
            INSERT INTO maintenance (title, description, status, affected_services, scheduled_start, scheduled_end,
                repeat_kind, repeat_cron, repeat_timezone)
            VALUES ($1, $2, 'scheduled', $3, $4, $5, $6, $7, $8)
            RETURNING id
            "#,
        )
        .bind(&row.title)
        .bind(&row.description)
        .bind(&row.affected_services)
        .bind(start)
        .bind(end)
        .bind(&row.repeat_kind)
        .bind(&row.repeat_cron)
        .bind(&row.repeat_timezone)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO maintenance_updates (maintenance_id, status, message) VALUES ($1, 'scheduled', 'Maintenance has been scheduled.')")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        planned.push((
            id,
            row.title,
            start,
            end,
            row.affected_services.unwrap_or_default(),
        ));
    }
    tx.commit().await?;
    for (id, title, start, end, services) in planned {
        notify(
            db,
            Event::MaintenanceScheduled {
                id,
                title,
                start,
                end,
                services,
            },
        );
    }
    Ok(())
}
