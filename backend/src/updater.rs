//! Updates from the panel. The optional updater container shares a folder
//! with AeroStat: it touches `alive` every few seconds, runs
//! `docker compose pull` and `up -d` when a `request` file shows up, and
//! writes `status` ("running", "done" or "failed" plus a time) and `log`.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Serialize;

/// The updater counts as there when `alive` changed this recently.
const ALIVE_SECONDS: u64 = 30;
const LOG_LINES: usize = 20;

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("UPDATES_DIR").unwrap_or_else(|_| "/data/updates".into()))
}

#[derive(Serialize)]
pub struct UpdaterState {
    /// The updater container runs.
    pub available: bool,
    /// An update was asked for and the updater has not picked it up yet.
    pub requested: bool,
    pub status: Option<String>,
    pub log: Option<String>,
}

fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(dir().join(name))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

pub fn state() -> UpdaterState {
    let alive = std::fs::metadata(dir().join("alive"))
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .is_some_and(|age| age < Duration::from_secs(ALIVE_SECONDS));
    let log = read("log").map(|text| {
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
    });
    UpdaterState {
        available: alive,
        requested: dir().join("request").exists(),
        status: read("status"),
        log,
    }
}

/// Asks the updater to pull the new images and restart AeroStat.
pub fn request() -> anyhow::Result<()> {
    if !state().available {
        anyhow::bail!("The updater container is not running");
    }
    std::fs::write(dir().join("request"), chrono::Utc::now().to_rfc3339())?;
    Ok(())
}
