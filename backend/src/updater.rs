//! Updates from the panel. The optional updater container shares a folder
//! with AeroStatus: it touches `alive` every few seconds, runs
//! `docker compose pull` and `up -d` when a `request` file shows up, and
//! writes `status` ("running", "done" or "failed" plus a time) and `log`.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Serialize;

/// The updater counts as there when `alive` changed this recently.
const ALIVE_LIMIT: Duration = Duration::from_secs(30);
/// An update that runs longer than this is seen as stuck.
const RUNNING_LIMIT: Duration = Duration::from_secs(30 * 60);
const LOG_LINES: usize = 20;

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("UPDATES_DIR").unwrap_or_else(|_| "/data/updates".into()))
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    /// Asked for, the updater has not picked it up yet.
    Requested,
    Downloading,
    Restarting,
    Done,
    Failed,
}

impl Phase {
    fn active(self) -> bool {
        matches!(
            self,
            Phase::Requested | Phase::Downloading | Phase::Restarting
        )
    }
}

#[derive(Serialize)]
pub struct UpdaterState {
    /// The updater container runs.
    pub available: bool,
    pub phase: Phase,
    /// How long ago the last update ended.
    pub finished_seconds: Option<u64>,
    /// The end of the output of an update that failed.
    pub log: Option<String>,
}

/// The files in the shared folder, with the times they last changed.
#[derive(Default)]
struct Files {
    alive: Option<SystemTime>,
    requested: bool,
    status: Option<(String, SystemTime)>,
    log: Option<(String, SystemTime)>,
}

impl Files {
    fn load() -> Self {
        Files {
            alive: changed_at("alive"),
            requested: dir().join("request").exists(),
            status: read("status"),
            log: read("log"),
        }
    }

    fn state(&self, now: SystemTime) -> UpdaterState {
        let age = |time: SystemTime| now.duration_since(time).unwrap_or_default();
        // Right after a long update `alive` is still old, `status` is not.
        let last_sign = self.alive.max(self.status.as_ref().map(|(_, time)| *time));
        let alive = last_sign.is_some_and(|time| age(time) < ALIVE_LIMIT);
        let phase = self.phase(alive, now);
        let finished = matches!(phase, Phase::Done | Phase::Failed);
        UpdaterState {
            // `alive` stands still while an update runs.
            available: alive || phase.active(),
            phase,
            finished_seconds: self
                .status
                .as_ref()
                .filter(|_| finished)
                .map(|(_, time)| age(*time).as_secs()),
            log: self
                .log
                .as_ref()
                .filter(|_| phase == Phase::Failed)
                .map(|(text, _)| last_lines(text)),
        }
    }

    fn phase(&self, alive: bool, now: SystemTime) -> Phase {
        if self.requested && alive {
            return Phase::Requested;
        }
        let Some((status, since)) = &self.status else {
            return Phase::Idle;
        };
        if status.starts_with("done") {
            return Phase::Done;
        }
        if status.starts_with("failed") {
            return Phase::Failed;
        }
        // The updater only touches `alive` between updates. When that is
        // newer than "running", it was restarted halfway.
        let interrupted = self
            .alive
            .is_some_and(|alive| alive > *since + Duration::from_secs(2));
        if interrupted || now.duration_since(*since).unwrap_or_default() > RUNNING_LIMIT {
            return Phase::Failed;
        }
        // `up -d` reports lines like "Container aerostatus-backend-1 Recreate",
        // `pull` never does. An older log is from the update before.
        let restarting = self
            .log
            .as_ref()
            .is_some_and(|(text, time)| time >= since && text.contains("Container "));
        if restarting {
            Phase::Restarting
        } else {
            Phase::Downloading
        }
    }
}

fn changed_at(name: &str) -> Option<SystemTime> {
    std::fs::metadata(dir().join(name))
        .and_then(|meta| meta.modified())
        .ok()
}

fn read(name: &str) -> Option<(String, SystemTime)> {
    let text = std::fs::read_to_string(dir().join(name)).ok()?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    Some((text, changed_at(name)?))
}

fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
}

pub fn state() -> UpdaterState {
    Files::load().state(SystemTime::now())
}

/// Asks the updater to pull the new images and restart AeroStatus.
pub fn request() -> anyhow::Result<()> {
    let state = state();
    if state.phase.active() {
        anyhow::bail!("An update is already running");
    }
    if !state.available {
        anyhow::bail!("The updater container is not running");
    }
    std::fs::write(dir().join("request"), chrono::Utc::now().to_rfc3339())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
    }

    fn running(log: Option<(&str, u64)>) -> Files {
        Files {
            alive: Some(at(100)),
            status: Some(("running 2026-12-22T17:00:00Z".into(), at(100))),
            log: log.map(|(text, time)| (text.to_string(), at(time))),
            ..Default::default()
        }
    }

    #[test]
    fn follows_an_update() {
        let mut files = Files {
            alive: Some(at(100)),
            ..Default::default()
        };
        assert_eq!(files.state(at(101)).phase, Phase::Idle);
        files.requested = true;
        assert_eq!(files.state(at(101)).phase, Phase::Requested);

        let pull = running(Some((" backend Pulling", 105))).state(at(200));
        assert_eq!(pull.phase, Phase::Downloading);
        assert!(pull.available, "alive stands still during an update");

        let up = running(Some((" Container aerostatus-backend-1  Recreate", 150)));
        assert_eq!(up.state(at(200)).phase, Phase::Restarting);
    }

    #[test]
    fn ignores_the_log_of_the_update_before() {
        let files = running(Some((" Container aerostatus-backend-1  Started", 50)));
        assert_eq!(files.state(at(101)).phase, Phase::Downloading);
    }

    #[test]
    fn interrupted_or_stuck_updates_fail() {
        let mut files = running(None);
        files.alive = Some(at(110));
        assert_eq!(files.state(at(112)).phase, Phase::Failed);
        assert_eq!(running(None).state(at(100 + 31 * 60)).phase, Phase::Failed);
    }

    #[test]
    fn shows_the_log_only_after_a_failure() {
        let mut files = running(Some(("pull access denied", 105)));
        assert!(files.state(at(110)).log.is_none());
        files.status = Some(("failed 2026-12-22T17:00:10Z".into(), at(110)));
        let state = files.state(at(115));
        assert_eq!(state.log.as_deref(), Some("pull access denied"));
        assert_eq!(state.finished_seconds, Some(5));
    }

    #[test]
    fn stays_available_right_after_a_long_update() {
        let mut files = running(None);
        files.status = Some(("failed 2026-12-22T17:05:00Z".into(), at(400)));
        assert!(files.state(at(402)).available);
        assert!(!files.state(at(440)).available);
    }
}
