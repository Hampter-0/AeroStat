//! Saves what a server check read and warns when a limit is reached. A server
//! that is over a limit is still up, so this is a warning of its own and not
//! a down message. It starts after a few readings in a row over the limit and
//! ends after as many clearly below it, so a short peak stays quiet.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Transaction};

use super::exporters::{Counters, Figures, Reading};
use crate::models::CheckResult;
use crate::notifications::{self, Event};

/// Readings in a row that start or end a warning.
const IN_A_ROW: i32 = 3;
/// How far below the limit counts as over with it, in percent or degrees.
const MARGIN: f64 = 2.0;
/// Two readings closer together say little, and further apart the average
/// hides everything in between.
const COUNTER_SECONDS: std::ops::RangeInclusive<f64> = 5.0..=3600.0;
/// 5 minute figures cover the day and week graphs, hourly ones the rest.
const DETAIL_DAYS: i32 = 8;
const HOURLY_DAYS: i32 = 370;

#[derive(sqlx::FromRow)]
struct State {
    name: String,
    read_at: Option<DateTime<Utc>>,
    counters: Option<Json<Counters>>,
    figures: Option<Json<Figures>>,
    streaks: Json<BTreeMap<String, i32>>,
    cpu_limit: Option<i32>,
    memory_limit: Option<i32>,
    disk_limit: Option<i32>,
    temperature_limit: Option<i32>,
    in_maintenance: bool,
}

/// One figure in the graphs.
struct Point {
    metric: &'static str,
    target: String,
    value: f64,
}

/// One figure that is held against a limit.
#[derive(Debug, Clone, PartialEq)]
struct Watched {
    metric: &'static str,
    target: String,
    value: f64,
    limit: f64,
}

#[derive(sqlx::FromRow)]
struct Open {
    id: i64,
    metric: String,
    target: String,
    value: f64,
}

/// Right after a check. Does nothing for other kinds of checks.
pub async fn after_check(db: &PgPool, result: &CheckResult) {
    let Some(reading) = &result.server else {
        return;
    };
    match save(db, &result.service_id, reading).await {
        Ok(events) => {
            for event in events {
                notifications::notify(db, event);
            }
        }
        Err(e) => tracing::warn!("Could not save the figures of {}: {e}", result.service_id),
    }
}

async fn save(db: &PgPool, id: &str, reading: &Reading) -> anyhow::Result<Vec<Event>> {
    let mut tx = db.begin().await?;
    // It may be deleted or changed to another kind of check meanwhile. Locked
    // before the rows below, in the same order as deleting a service does.
    let still_server: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM services WHERE id = $1 AND check_type = 'server' FOR KEY SHARE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if still_server.is_none() {
        return Ok(Vec::new());
    }
    sqlx::query("INSERT INTO server_state (service_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Locked, so a "Test now" next to a planned check can't count twice.
    let state: State = sqlx::query_as(
        r#"
        SELECT s.name, st.read_at, st.counters, st.figures, st.streaks,
               s.cpu_limit, s.memory_limit, s.disk_limit, s.temperature_limit,
               EXISTS (
                   SELECT 1 FROM maintenance m WHERE s.id = ANY(m.affected_services) AND m.status = 'in_progress'
               ) AS in_maintenance
        FROM server_state st JOIN services s ON s.id = st.service_id
        WHERE st.service_id = $1
        FOR UPDATE OF st
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    let now = Utc::now();
    let mut figures = reading.figures.clone();
    let mut counters = reading.counters;
    let mut counted_at = now;
    if let (Some(at), Some(before)) = (state.read_at, &state.counters) {
        let seconds = (now - at).num_milliseconds() as f64 / 1000.0;
        if seconds < *COUNTER_SECONDS.start() {
            // Too soon to say anything, so the next reading still counts
            // from the earlier one.
            counters = before.0;
            counted_at = at;
            if let Some(last) = &state.figures {
                figures.cpu = last.cpu;
                figures.received = last.received;
                figures.sent = last.sent;
            }
        } else if seconds <= *COUNTER_SECONDS.end() {
            use_counters(&mut figures, &before.0, &counters, seconds);
        }
    }

    add_points(&mut tx, id, points(&figures)).await?;

    let watched = watched(&figures, &state);
    let open: Vec<Open> = sqlx::query_as(
        "SELECT id, metric, target, value FROM server_warnings WHERE service_id = $1 AND ended_at IS NULL",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let mut streaks: BTreeMap<String, i32> = BTreeMap::new();
    let mut reached: Vec<String> = Vec::new();
    let mut cleared: Vec<String> = Vec::new();

    for figure in &watched {
        let warning = open
            .iter()
            .find(|w| w.metric == figure.metric && w.target == figure.target);
        let key = format!("{}|{}", figure.metric, figure.target);
        let before = state.streaks.0.get(&key).copied().unwrap_or(0);
        let streak = next_streak(figure, before);
        streaks.insert(key, streak);
        match warning {
            None if streak >= needed(figure.metric) && !state.in_maintenance => {
                sqlx::query(
                    "INSERT INTO server_warnings (service_id, metric, target, message, value) VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(id)
                .bind(figure.metric)
                .bind(&figure.target)
                .bind(describe(figure))
                .bind(figure.value)
                .execute(&mut *tx)
                .await?;
                reached.push(with_limit(figure));
            }
            Some(warning) if streak <= -needed(figure.metric) => {
                end_warning(&mut tx, warning.id).await?;
                cleared.push(format!("{}.", describe(figure)));
            }
            Some(warning) if figure.value > warning.value => {
                sqlx::query("UPDATE server_warnings SET message = $2, value = $3 WHERE id = $1")
                    .bind(warning.id)
                    .bind(describe(figure))
                    .bind(figure.value)
                    .execute(&mut *tx)
                    .await?;
            }
            _ => {}
        }
    }
    // The limit was removed, or the disk is not there anymore. A figure that
    // is missing because an exporter did not answer keeps its warning.
    if figures.problems.is_empty() {
        for warning in &open {
            let gone = !watched
                .iter()
                .any(|f| f.metric == warning.metric && f.target == warning.target);
            if gone && (warning.metric != "cpu" || state.cpu_limit.is_none()) {
                end_warning(&mut tx, warning.id).await?;
            }
        }
    }

    sqlx::query(
        "UPDATE server_state SET counters = $2, figures = $3, streaks = $4, read_at = $5 WHERE service_id = $1",
    )
    .bind(id)
    .bind(Json(counters))
    .bind(Json(&figures))
    .bind(Json(&streaks))
    .bind(counted_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut events = Vec::new();
    if !reached.is_empty() {
        tracing::info!("{} is over a limit: {}", state.name, reached.join(" "));
        events.push(Event::ServerLimit {
            service_id: id.to_string(),
            lines: reached,
        });
    }
    if !cleared.is_empty() {
        events.push(Event::ServerNormal {
            service_id: id.to_string(),
            lines: cleared,
        });
    }
    Ok(events)
}

async fn end_warning(tx: &mut Transaction<'_, Postgres>, id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE server_warnings SET ended_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Forgets the last reading and ends open warnings, for a service that now
/// checks something else. The graphs stay.
pub async fn start_over(tx: &mut Transaction<'_, Postgres>, id: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM server_state WHERE service_id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "UPDATE server_warnings SET ended_at = now() WHERE service_id = $1 AND ended_at IS NULL",
    )
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Turns the counters of two readings into a percentage and speeds. A counter
/// that went down means the server restarted, then there is nothing to say.
fn use_counters(figures: &mut Figures, before: &Counters, now: &Counters, seconds: f64) {
    if let (Some((idle_before, total_before)), Some((idle, total))) = (before.cpu, now.cpu) {
        let passed = total - total_before;
        // Idle time can step back a little on some kernels.
        let idle_passed = (idle - idle_before).max(0.0);
        if passed > 0.0 {
            figures.cpu = Some((100.0 - idle_passed * 100.0 / passed).clamp(0.0, 100.0));
        }
    }
    if let (Some((in_before, out_before)), Some((received, sent))) = (before.network, now.network) {
        if received >= in_before && sent >= out_before {
            figures.received = Some((received - in_before) / seconds);
            figures.sent = Some((sent - out_before) / seconds);
        }
    }
}

fn points(figures: &Figures) -> Vec<Point> {
    let mut points = Vec::new();
    let mut add = |metric: &'static str, target: &str, value: Option<f64>| {
        if let Some(value) = value {
            points.push(Point {
                metric,
                target: target.to_string(),
                value,
            });
        }
    };
    add("cpu", "", figures.cpu);
    add("memory", "", figures.memory.as_ref().map(|m| m.percent));
    add("received", "", figures.received);
    add("sent", "", figures.sent);
    for disk in &figures.disks {
        add("disk", &disk.name, Some(disk.percent));
    }
    for drive in &figures.drives {
        add("drive_temperature", &drive.name, drive.temperature);
    }
    for gpu in &figures.gpus {
        add("gpu_temperature", &gpu.name, gpu.temperature);
        add("gpu", &gpu.name, gpu.busy);
        add(
            "gpu_memory",
            &gpu.name,
            gpu.memory.as_ref().map(|m| m.percent),
        );
    }
    points
}

async fn add_points(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    points: Vec<Point>,
) -> sqlx::Result<()> {
    if points.is_empty() {
        return Ok(());
    }
    let metrics: Vec<&str> = points.iter().map(|p| p.metric).collect();
    let targets: Vec<&str> = points.iter().map(|p| p.target.as_str()).collect();
    let values: Vec<f64> = points.iter().map(|p| p.value).collect();
    sqlx::query(
        r#"
        INSERT INTO server_metrics (service_id, minutes, metric, target, bucket, total, samples, highest)
        SELECT $1, r.minutes, p.metric, p.target,
               to_timestamp(floor(extract(epoch FROM now()) / (r.minutes * 60)) * (r.minutes * 60)),
               p.value, 1, p.value
        FROM UNNEST($2::text[], $3::text[], $4::float8[]) AS p (metric, target, value)
        CROSS JOIN (VALUES (5::smallint), (60::smallint)) AS r (minutes)
        ON CONFLICT (service_id, minutes, bucket, metric, target) DO UPDATE
        SET total = server_metrics.total + EXCLUDED.total,
            samples = server_metrics.samples + 1,
            highest = GREATEST(server_metrics.highest, EXCLUDED.highest)
        "#,
    )
    .bind(id)
    .bind(&metrics)
    .bind(&targets)
    .bind(&values)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn watched(figures: &Figures, state: &State) -> Vec<Watched> {
    let mut watched = Vec::new();
    let mut add = |metric: &'static str, target: &str, value: Option<f64>, limit: Option<i32>| {
        if let (Some(value), Some(limit)) = (value, limit) {
            watched.push(Watched {
                metric,
                target: target.to_string(),
                value,
                limit: f64::from(limit),
            });
        }
    };
    add("cpu", "", figures.cpu, state.cpu_limit);
    add(
        "memory",
        "",
        figures.memory.as_ref().map(|m| m.percent),
        state.memory_limit,
    );
    for disk in &figures.disks {
        add("disk", &disk.name, Some(disk.percent), state.disk_limit);
    }
    for drive in &figures.drives {
        add(
            "drive_temperature",
            &drive.name,
            drive.temperature,
            state.temperature_limit,
        );
        // A failing drive always warns, there is nothing to choose.
        let failing = drive
            .healthy
            .map(|healthy| if healthy { 0.0 } else { 100.0 });
        add("drive_health", &drive.name, failing, Some(100));
    }
    for gpu in &figures.gpus {
        add(
            "gpu_temperature",
            &gpu.name,
            gpu.temperature,
            state.temperature_limit,
        );
    }
    watched
}

/// A drive says it is failing or not, so one reading is enough.
fn needed(metric: &str) -> i32 {
    if metric == "drive_health" {
        1
    } else {
        IN_A_ROW
    }
}

/// Counts up while over the limit and down while clearly below it. In between
/// it starts again at zero, so nothing changes.
fn next_streak(figure: &Watched, before: i32) -> i32 {
    let most = needed(figure.metric);
    if figure.value >= figure.limit {
        (before.max(0) + 1).min(most)
    } else if figure.value < figure.limit - MARGIN {
        (before.min(0) - 1).max(-most)
    } else {
        0
    }
}

/// "Disk / is 92% full".
fn describe(figure: &Watched) -> String {
    let value = figure.value.floor();
    let target = &figure.target;
    match figure.metric {
        "cpu" => format!("CPU is at {value}%"),
        "memory" => format!("Memory is {value}% full"),
        "disk" => format!("Disk {target} is {value}% full"),
        "drive_temperature" => format!("Drive {target} is {value} °C"),
        "gpu_temperature" => format!("{target} is {value} °C"),
        _ if figure.value >= figure.limit => format!("Drive {target} says it is failing"),
        _ => format!("Drive {target} says it is healthy"),
    }
}

fn with_limit(figure: &Watched) -> String {
    let text = describe(figure);
    match figure.metric {
        "drive_health" => format!("{text}. Make a backup and replace it soon."),
        "drive_temperature" | "gpu_temperature" => format!("{text}, limit {} °C.", figure.limit),
        _ => format!("{text}, limit {}%.", figure.limit),
    }
}

/// Removes figures that no graph shows anymore, once a day.
pub async fn cleanup(db: &PgPool) -> anyhow::Result<()> {
    for (minutes, days) in [(5_i16, DETAIL_DAYS), (60, HOURLY_DAYS)] {
        loop {
            let removed = sqlx::query(
                r#"
                DELETE FROM server_metrics WHERE ctid = ANY(ARRAY(
                    SELECT ctid FROM server_metrics
                    WHERE minutes = $1 AND bucket < now() - make_interval(days => $2) LIMIT 5000
                ))
                "#,
            )
            .bind(minutes)
            .bind(days)
            .execute(db)
            .await?
            .rows_affected();
            if removed < 5000 {
                break;
            }
        }
    }
    sqlx::query("DELETE FROM server_warnings WHERE ended_at < now() - make_interval(days => $1)")
        .bind(HOURLY_DAYS)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(value: f64) -> Watched {
        Watched {
            metric: "disk",
            target: "/".into(),
            value,
            limit: 90.0,
        }
    }

    #[test]
    fn needs_a_few_readings_in_a_row() {
        let mut streak = 0;
        let mut seen = Vec::new();
        for value in [
            91.0, 95.0, 80.0, 90.0, 90.0, 99.0, 99.0, 89.0, 80.0, 80.0, 80.0,
        ] {
            streak = next_streak(&disk(value), streak);
            seen.push(streak);
        }
        assert_eq!(seen, [1, 2, -1, 1, 2, 3, 3, 0, -1, -2, -3]);
    }

    #[test]
    fn a_failing_drive_warns_at_once() {
        let mut drive = disk(100.0);
        drive.metric = "drive_health";
        drive.limit = 100.0;
        assert!(next_streak(&drive, 0) >= needed("drive_health"));
        assert_eq!(
            with_limit(&drive),
            "Drive / says it is failing. Make a backup and replace it soon."
        );
        drive.value = 0.0;
        assert!(next_streak(&drive, 1) <= -needed("drive_health"));
    }

    #[test]
    fn counters_become_figures() {
        let before = Counters {
            cpu: Some((100.0, 200.0)),
            network: Some((1000.0, 500.0)),
        };
        let now = Counters {
            cpu: Some((130.0, 320.0)),
            network: Some((7000.0, 1100.0)),
        };
        let mut figures = Figures::default();
        use_counters(&mut figures, &before, &now, 60.0);
        assert_eq!(figures.cpu, Some(75.0));
        assert_eq!(figures.received, Some(100.0));
        assert_eq!(figures.sent, Some(10.0));

        // After a restart the counters start at zero again.
        let mut figures = Figures::default();
        use_counters(&mut figures, &now, &before, 60.0);
        assert_eq!(figures.cpu, None);
        assert_eq!(figures.received, None);
    }

    #[test]
    fn messages() {
        assert_eq!(with_limit(&disk(92.7)), "Disk / is 92% full, limit 90%.");
        assert_eq!(describe(&disk(71.2)), "Disk / is 71% full");
    }
}
