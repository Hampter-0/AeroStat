use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::sync::RwLock;

const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

const FEED_URL: &str = "https://github.com/Hampter-0/AeroStatus/releases.atom";

const IMAGE_TAG_URL: &str = "https://hub.docker.com/v2/repositories/hampternom";
const IMAGES: [&str; 2] = ["aerostatus-backend", "aerostatus-frontend"];
const USER_AGENT: &str = concat!(
    "AeroStatus/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Hampter-0/AeroStatus)"
);

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct LatestRelease {
    pub version: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub url: String,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Default)]
pub struct UpdateState {
    pub latest: Option<LatestRelease>,
    /// Newest first, drafts and prereleases left out.
    pub releases: Vec<ReleaseInfo>,
    pub checked_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
}

pub type UpdateCache = Arc<RwLock<UpdateState>>;

/// Asks GitHub for the latest release every few hours. Only the release
/// version is read; nothing about this installation is sent.
pub fn spawn(cache: UpdateCache, db: sqlx::PgPool) {
    tokio::spawn(async move {
        loop {
            check(&cache).await;
            mail_new_version(&cache, &db).await;
            tokio::time::sleep(INTERVAL).await;
        }
    });
}

/// Mails admins once per new version. The last mailed version is kept in the
/// settings, so a restart doesn't send it again.
async fn mail_new_version(cache: &UpdateCache, db: &sqlx::PgPool) {
    let Some(latest) = cache.read().await.latest.clone() else {
        return;
    };
    if !is_newer(&latest.version, CURRENT_VERSION) {
        return;
    }
    let claimed: Result<Option<(String,)>, sqlx::Error> = sqlx::query_as(
        r#"
        INSERT INTO settings (key, value) VALUES ('update_mailed_version', $1)
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        WHERE settings.value IS DISTINCT FROM EXCLUDED.value
        RETURNING key
        "#,
    )
    .bind(&latest.version)
    .fetch_optional(db)
    .await;
    if !matches!(claimed, Ok(Some(_))) {
        return;
    }
    crate::notifications::notify_admins(
        db,
        crate::notifications::AdminNotice {
            kind: "admin_update_available",
            title: format!("AeroStatus v{} is available", latest.version),
            description: format!(
                "You run v{CURRENT_VERSION}. Pull the new images with docker compose pull and docker compose up -d. Release notes: {}",
                latest.url
            ),
            fields: Vec::new(),
            path: "/manage/system",
            actor: None,
        },
    );
}

/// One check at a time. A click while a check runs waits for that one
/// instead of asking GitHub a second time.
static RUNNING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The "Check for updates" button: always asks GitHub again.
pub async fn check_now(cache: &UpdateCache) {
    let asked_at = Utc::now();
    let _running = RUNNING.lock().await;
    let checked_meanwhile = cache
        .read()
        .await
        .checked_at
        .is_some_and(|at| at >= asked_at);
    if !checked_meanwhile {
        check(cache).await;
    }
}

async fn check(cache: &UpdateCache) {
    let result = match fetch_releases().await {
        Ok(releases) => Ok(without_unbuilt(releases).await),
        Err(e) => Err(e),
    };
    let mut state = cache.write().await;
    state.checked_at = Some(Utc::now());
    match result {
        Ok(releases) => {
            state.error = None;
            // The highest version, not the most recently published one, in
            // case an older line gets a patch release later.
            let newest = releases
                .iter()
                .fold(None::<&ReleaseInfo>, |best, release| match best {
                    Some(best) if !is_newer(&release.version, &best.version) => Some(best),
                    _ => Some(release),
                });
            if let Some(newest) = newest {
                state.latest = Some(LatestRelease {
                    version: newest.version.clone(),
                    url: newest.url.clone(),
                });
            }
            state.releases = releases;
        }
        Err(e) => {
            tracing::warn!("Update check failed: {e}");
            state.error = Some("Could not reach GitHub".to_string());
        }
    }
}

fn client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()?)
}

/// Leaves out versions newer than this one whose images aren't on Docker Hub
/// yet, so nobody is told to pull an image that doesn't exist. When Docker
/// Hub can't be reached, the version is kept, like before this check.
async fn without_unbuilt(releases: Vec<ReleaseInfo>) -> Vec<ReleaseInfo> {
    let Ok(client) = client() else {
        return releases;
    };
    let mut kept = Vec::with_capacity(releases.len());
    for release in releases {
        if is_newer(&release.version, CURRENT_VERSION)
            && !images_built(&client, &release.version).await
        {
            continue;
        }
        kept.push(release);
    }
    kept
}

async fn images_built(client: &reqwest::Client, version: &str) -> bool {
    for image in IMAGES {
        let url = format!("{IMAGE_TAG_URL}/{image}/tags/{version}");
        match client.get(&url).send().await {
            Ok(response) if response.status() == reqwest::StatusCode::NOT_FOUND => return false,
            Ok(_) => {}
            Err(e) => tracing::debug!("Could not ask Docker Hub about {image}:{version}: {e}"),
        }
    }
    true
}

async fn fetch_releases() -> anyhow::Result<Vec<ReleaseInfo>> {
    let client = client()?;
    let feed = client
        .get(FEED_URL)
        .header("accept", "application/atom+xml")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    Ok(parse_feed(&feed))
}

/// Reads the releases out of the Atom feed: the tag from each entry's link
/// and its time. Tags with a pre-release part, like v1.0.0-rc1, are skipped.
fn parse_feed(feed: &str) -> Vec<ReleaseInfo> {
    feed.split("<entry>")
        .skip(1)
        .filter_map(|entry| {
            let entry = entry.split("</entry>").next()?;
            let link = between(
                entry,
                "<link rel=\"alternate\" type=\"text/html\" href=\"",
                "\"",
            )?;
            let tag = link.rsplit("/releases/tag/").next()?;
            let version = tag.trim_start_matches('v');
            if version.contains('-') || parse_version(version).is_none() {
                return None;
            }
            let published_at = between(entry, "<updated>", "</updated>")
                .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
                .map(|time| time.with_timezone(&Utc));
            Some(ReleaseInfo {
                version: version.to_string(),
                url: link.to_string(),
                published_at,
            })
        })
        .collect()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let rest = &text[from..];
    Some(&rest[..rest.find(end)?])
}

fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.split('-').next()?.parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_newer, parse_feed};

    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>tag:github.com,2008:Repository/1/v0.32.4</id>
    <updated>2026-12-01T12:43:53Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/Hampter-0/AeroStatus/releases/tag/v0.32.4"/>
    <title>v0.32.4</title>
  </entry>
  <entry>
    <updated>2026-11-30T09:00:00Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/Hampter-0/AeroStatus/releases/tag/v1.0.0-rc1"/>
  </entry>
  <entry>
    <updated>2026-11-29T09:00:00Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/Hampter-0/AeroStatus/releases/tag/v0.32.3"/>
  </entry>
</feed>"#;

    #[test]
    fn reads_releases_from_the_feed() {
        let releases = parse_feed(FEED);
        let versions: Vec<&str> = releases.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(versions, ["0.32.4", "0.32.3"]);
        assert_eq!(
            releases[0].url,
            "https://github.com/Hampter-0/AeroStatus/releases/tag/v0.32.4"
        );
        assert_eq!(
            releases[0].published_at.unwrap().to_rfc3339(),
            "2026-12-01T12:43:53+00:00"
        );
        assert!(parse_feed("<html>not a feed</html>").is_empty());
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.4.0", "0.3.0"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
        assert!(!is_newer("nonsense", "0.3.0"));
    }
}
