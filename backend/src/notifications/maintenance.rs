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

/// Puts an entry on the timeline for something the schedule did, unless the
/// newest entry already says so. It always lands on top, also when the
/// maintenance was added after it took place.
pub(crate) async fn add_schedule_entry(
    db: &mut sqlx::PgConnection,
    id: i64,
    status: &str,
    message: &str,
    at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO maintenance_updates (maintenance_id, status, message, created_at)
        SELECT $1, $2, $3, GREATEST($4, (
            SELECT MAX(created_at) + interval '1 millisecond' FROM maintenance_updates WHERE maintenance_id = $1
        ))
        WHERE (
            SELECT status FROM maintenance_updates WHERE maintenance_id = $1
            ORDER BY created_at DESC, id DESC LIMIT 1
        ) IS DISTINCT FROM $2
        "#,
    )
    .bind(id)
    .bind(status)
    .bind(message)
    .bind(at)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn check_maintenance(db: &PgPool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let started: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET start_notified = true
        WHERE NOT start_notified AND status <> 'cancelled' AND scheduled_start <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in &started {
        if row.scheduled_end > Utc::now() {
            add_schedule_entry(
                &mut tx,
                row.id,
                "in_progress",
                "Maintenance has started.",
                row.scheduled_start,
            )
            .await?;
        }
    }
    let ended: Vec<MaintenanceRow> = sqlx::query_as(
        r#"
        UPDATE maintenance SET end_notified = true
        WHERE NOT end_notified AND status <> 'cancelled' AND scheduled_end <= now()
        RETURNING id, title, scheduled_start, scheduled_end, affected_services
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in &ended {
        add_schedule_entry(
            &mut tx,
            row.id,
            "completed",
            "Maintenance is complete.",
            row.scheduled_end,
        )
        .await?;
    }
    tx.commit().await?;

    let changed = !started.is_empty() || !ended.is_empty();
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
    planned_start: Option<DateTime<Utc>>,
    planned_end: Option<DateTime<Utc>>,
    repeat_kind: String,
    repeat_cron: Option<String>,
    repeat_timezone: Option<String>,
}

impl RepeatRow {
    /// The start and length the series repeats: the planned ones when an
    /// update moved this window.
    fn planned(&self) -> (DateTime<Utc>, chrono::Duration) {
        let start = self.planned_start.unwrap_or(self.scheduled_start);
        let end = self.planned_end.unwrap_or(self.scheduled_end);
        let mut length = end - start;
        if length <= chrono::Duration::zero() {
            length = self.scheduled_end - self.scheduled_start;
        }
        (start, length)
    }
}

/// Makes the next window of each recurring maintenance whose window is over.
/// The repeat rule moves to the new window, so each series has one.
pub(super) async fn plan_next_windows(db: &PgPool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let due: Vec<RepeatRow> = sqlx::query_as(
        r#"
        SELECT id, title, description, affected_services, scheduled_start, scheduled_end,
            planned_start, planned_end, repeat_kind, repeat_cron, repeat_timezone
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
        let (planned_start, length) = row.planned();
        let Some(start) = crate::services::maintenance_repeat::next_start(
            &row.repeat_kind,
            row.repeat_cron.as_deref(),
            tz,
            planned_start,
            Utc::now(),
        ) else {
            tracing::warn!(
                "Recurring maintenance {} has no next time, it stops",
                row.id
            );
            continue;
        };
        let end = start + length;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn row(planned: Option<(&str, &str)>) -> RepeatRow {
        RepeatRow {
            id: 1,
            title: "Reboot".into(),
            description: None,
            affected_services: None,
            scheduled_start: at("2026-12-18T14:52:00Z"),
            scheduled_end: at("2026-12-18T14:55:00Z"),
            planned_start: planned.map(|(start, _)| at(start)),
            planned_end: planned.map(|(_, end)| at(end)),
            repeat_kind: "weekly".into(),
            repeat_cron: None,
            repeat_timezone: None,
        }
    }

    #[test]
    fn a_series_repeats_the_planned_times() {
        let (start, length) = row(Some(("2026-12-18T15:00:00Z", "2026-12-18T17:00:00Z"))).planned();
        assert_eq!(start, at("2026-12-18T15:00:00Z"));
        assert_eq!(length, chrono::Duration::hours(2));

        let (start, length) = row(None).planned();
        assert_eq!(start, at("2026-12-18T14:52:00Z"));
        assert_eq!(length, chrono::Duration::minutes(3));
    }
}
