//! Down and up after each check, and messages for a whole group.

use super::*;

/// Called after every check. Sends "down" once the set number of checks in a
/// row failed (two by default, so a single hiccup stays quiet) and "up" on the
/// first good check after such an outage.
pub(super) type RecentCheck = (String, DateTime<Utc>, Option<i32>, Option<String>);

pub async fn after_check(db: &PgPool, service_id: &str) {
    let global = crate::site_settings::down_after_checks(db).await.max(1) as usize;
    let own: Option<i32> =
        sqlx::query_scalar("SELECT down_after_checks FROM services WHERE id = $1")
            .bind(service_id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .flatten();
    let needed = match own {
        Some(count) => count.max(1) as usize,
        None => global,
    };
    let rows: Vec<RecentCheck> = match sqlx::query_as(
        "SELECT status, checked_at, status_code, error FROM metrics WHERE service_id = $1 ORDER BY checked_at DESC LIMIT $2",
    )
    .bind(service_id)
    .bind(needed as i64 + 1)
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!("Could not read recent checks for {service_id}: {e}");
            return;
        }
    };
    let offline = |index: usize| {
        rows.get(index)
            .map(|row| row.0 == "offline")
            .unwrap_or(false)
    };
    let online = |index: usize| {
        rows.get(index)
            .map(|row| row.0 == "online")
            .unwrap_or(false)
    };

    let all_offline = |from: usize, to: usize| (from..to).all(offline);
    // Most checks change nothing, so the group is only looked up when the
    // service goes down, stays down or comes back.
    let went_down = all_offline(0, needed);
    let came_back = online(0) && all_offline(1, needed + 1);
    if !went_down && !came_back {
        return;
    }
    let group = together_group(db, service_id).await;

    if went_down && (rows.len() <= needed || online(needed)) {
        let since = rows[needed - 1].1;
        if let Some(group) = group {
            group_went_down(db, &group, service_id, global, &rows[0], since).await;
            return;
        }
        mark_down_notified(db, service_id).await;
        notify(
            db,
            Event::ServiceDown {
                service_id: service_id.to_string(),
                status_code: rows[0].2,
                error: rows[0].3.clone(),
                since,
                repeat: false,
            },
        );
    } else if went_down {
        if let Some(group) = group {
            resend_if_due(db, &group, service_id, global, &rows[0]).await;
        } else {
            resend_service_if_due(db, service_id, &rows[0]).await;
        }
    } else if came_back {
        if let Some(group) = group {
            group_maybe_up(db, &group, global).await;
            return;
        }
        let _ = sqlx::query("UPDATE services SET down_notified_at = NULL WHERE id = $1")
            .bind(service_id)
            .execute(db)
            .await;
        let down_since = outage_start(db, service_id, rows[0].1)
            .await
            .unwrap_or(rows[needed].1);
        notify(
            db,
            Event::ServiceUp {
                service_id: service_id.to_string(),
                down_since,
            },
        );
    }
}

/// The first failed check of the outage that is going on at `at`.
async fn outage_start(db: &PgPool, service_id: &str, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let since: Option<(Option<DateTime<Utc>>,)> = sqlx::query_as(
        r#"
        SELECT MIN(checked_at) FROM metrics
        WHERE service_id = $1 AND status = 'offline'
          AND checked_at > COALESCE(
              (SELECT MAX(checked_at) FROM metrics WHERE service_id = $1 AND status = 'online' AND checked_at < $2),
              '-infinity'::timestamptz)
        "#,
    )
    .bind(service_id)
    .bind(at)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    since.and_then(|(at,)| at)
}

async fn mark_down_notified(db: &PgPool, service_id: &str) {
    let _ = sqlx::query("UPDATE services SET down_notified_at = now() WHERE id = $1")
        .bind(service_id)
        .execute(db)
        .await;
}

/// While a service stays down, repeats its down message every
/// `resend_minutes`. Services in a group that notifies together use the
/// group's setting instead.
async fn resend_service_if_due(db: &PgPool, service_id: &str, last: &RecentCheck) {
    let due = sqlx::query(
        r#"
        UPDATE services SET down_notified_at = now()
        WHERE id = $1 AND resend_minutes > 0 AND paused_at IS NULL
          AND down_notified_at <= now() - make_interval(mins => resend_minutes)
        "#,
    )
    .bind(service_id)
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .unwrap_or(false);
    if !due {
        return;
    }
    let since = outage_start(db, service_id, last.1).await.unwrap_or(last.1);
    notify(
        db,
        Event::ServiceDown {
            service_id: service_id.to_string(),
            status_code: last.2,
            error: last.3.clone(),
            since,
            repeat: true,
        },
    );
}

/// A group that has "notify for the whole group" on.
#[derive(sqlx::FromRow)]
pub(super) struct TogetherGroup {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) resend_minutes: Option<i32>,
}

pub(super) async fn together_group(db: &PgPool, service_id: &str) -> Option<TogetherGroup> {
    sqlx::query_as(
        r#"
        SELECT g.id, g.name, g.resend_minutes FROM services s
        JOIN groups g ON g.id = s.group_id
        WHERE s.id = $1 AND g.notify_together
        "#,
    )
    .bind(service_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
}

/// Services in the group whose last checks all failed: their own number of
/// checks, or `needed` from the site setting. Paused services don't count.
pub(super) async fn down_in_group(db: &PgPool, group_id: &str, needed: usize) -> Vec<String> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT s.id FROM services s
        CROSS JOIN LATERAL (
            SELECT COUNT(*) AS checks, bool_and(status = 'offline') AS failed
            FROM (
                SELECT status FROM metrics WHERE service_id = s.id
                ORDER BY checked_at DESC LIMIT COALESCE(s.down_after_checks, $2)
            ) recent
        ) r
        WHERE s.group_id = $1 AND s.paused_at IS NULL
          AND r.checks >= COALESCE(s.down_after_checks, $2) AND r.failed
        ORDER BY s.sort_order, s.name
        "#,
    )
    .bind(group_id)
    .bind(needed as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter().map(|(id,)| id).collect()
}

/// The first service to go down claims the group, so services that fail at
/// the same moment still send one message.
pub(super) async fn group_went_down(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
    since: DateTime<Utc>,
) {
    let claimed = sqlx::query(
        "UPDATE groups SET down_since = $2, last_notified_at = now() WHERE id = $1 AND down_since IS NULL",
    )
    .bind(&group.id)
    .bind(since)
    .execute(db)
    .await
    .map(|done| done.rows_affected() == 1)
    .unwrap_or(false);
    if claimed {
        send_group_down(db, group, service_id, needed, last, since, false).await;
    }
}

pub(super) async fn send_group_down(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
    since: DateTime<Utc>,
    repeat: bool,
) {
    let mut down = down_in_group(db, &group.id, needed).await;
    if !down.iter().any(|id| id == service_id) {
        down.insert(0, service_id.to_string());
    }
    notify(
        db,
        Event::GroupDown {
            group: group.name.clone(),
            cause: service_id.to_string(),
            down,
            status_code: last.2,
            error: last.3.clone(),
            since,
            repeat,
        },
    );
}

/// While the group stays down, repeats the message every `resend_minutes`.
pub(super) async fn resend_if_due(
    db: &PgPool,
    group: &TogetherGroup,
    service_id: &str,
    needed: usize,
    last: &RecentCheck,
) {
    let Some(minutes) = group.resend_minutes.filter(|minutes| *minutes > 0) else {
        return;
    };
    let due: Option<(DateTime<Utc>,)> = sqlx::query_as(
        r#"
        UPDATE groups SET last_notified_at = now()
        WHERE id = $1 AND down_since IS NOT NULL
          AND last_notified_at <= now() - make_interval(mins => $2)
        RETURNING down_since
        "#,
    )
    .bind(&group.id)
    .bind(minutes)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if let Some((since,)) = due {
        send_group_down(db, group, service_id, needed, last, since, true).await;
    }
}

/// Sends "back up" once nothing in the group is down any more.
pub(super) async fn group_maybe_up(db: &PgPool, group: &TogetherGroup, needed: usize) {
    if !down_in_group(db, &group.id, needed).await.is_empty() {
        return;
    }
    let cleared: Option<(DateTime<Utc>,)> = sqlx::query_as(
        "UPDATE groups g SET down_since = NULL, last_notified_at = NULL FROM (SELECT id, down_since AS was FROM groups WHERE id = $1 AND down_since IS NOT NULL FOR UPDATE) old WHERE g.id = old.id RETURNING old.was",
    )
    .bind(&group.id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if let Some((down_since,)) = cleared {
        notify(
            db,
            Event::GroupUp {
                group: group.name.clone(),
                down_since,
            },
        );
    }
}

/// A paused service no longer keeps its group down, so the group can send
/// "up" when everything else in it works.
pub async fn after_pause(db: &PgPool, service_id: &str) {
    let Some(group) = together_group(db, service_id).await else {
        return;
    };
    let global = crate::site_settings::down_after_checks(db).await.max(1) as usize;
    group_maybe_up(db, &group, global).await;
}
