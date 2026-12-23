use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use chrono::{DateTime, Duration, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

pub const SITE_NAME: &str = "site_name";
pub const SITE_DESCRIPTION: &str = "site_description";
pub const CONTACT_URL: &str = "contact_url";
/// Who the site belongs to and their website, for the copyright line.
pub const COMPANY_NAME: &str = "company_name";
pub const COMPANY_URL: &str = "company_url";
pub const PRIMARY_COLOR: &str = "primary_color";
pub const TIMEZONE: &str = "timezone";
pub const METRICS_RETENTION_DAYS: &str = "metrics_retention_days";
/// Days to keep the activity log, the notification deliveries and the details
/// of single checks (status code, error, headers).
pub const ACTIVITY_RETENTION_DAYS: &str = "activity_retention_days";
pub const DELIVERY_RETENTION_DAYS: &str = "delivery_retention_days";
pub const DETAILS_RETENTION_DAYS: &str = "details_retention_days";
pub const DEFAULT_ACTIVITY_DAYS: i32 = 365;
pub const DEFAULT_DELIVERY_DAYS: i32 = 30;
pub const DEFAULT_DETAILS_DAYS: i32 = 7;
/// The address visitors use, for links in notifications and for passkeys.
pub const PUBLIC_URL: &str = "public_url";
/// The secret part of the maintenance calendar address. Not in `KEYS`, so
/// only the notifications settings can read or change it.
pub const CALENDAR_TOKEN: &str = "calendar_token";
/// "true" puts services hidden from the status page in the calendar too.
pub const CALENDAR_HIDDEN: &str = "calendar_hidden_services";
/// Failed checks in a row before a service counts as down and people get a message.
pub const DOWN_AFTER_CHECKS: &str = "down_after_checks";
pub const DEFAULT_DOWN_AFTER_CHECKS: i64 = 2;
/// A service counts as slow when this many of the last SLOW_WINDOW checks
/// were above its own limit. The default of 3 of 5 keeps one hiccup quiet.
pub const SLOW_CHECKS: &str = "slow_checks";
pub const DEFAULT_SLOW_CHECKS: i64 = 3;
pub const SLOW_WINDOW: &str = "slow_window";
pub const DEFAULT_SLOW_WINDOW: i64 = 5;
/// "off", "daily" or "weekly". Scheduled backups run after 03:00 in the site's timezone.
pub const BACKUP_SCHEDULE: &str = "backup_schedule";
pub const DEFAULT_BACKUP_SCHEDULE: &str = "daily";
/// How many scheduled backups to keep.
pub const BACKUP_KEEP: &str = "backup_keep";
pub const DEFAULT_BACKUP_KEEP: i64 = 7;
/// "true" or "false": make a backup on start when a new version is about to change the database.
pub const BACKUP_BEFORE_UPDATE: &str = "backup_before_update";
/// Notices the status page leaves out, comma separated. Empty shows them all,
/// so a new kind of notice shows up until someone hides it.
pub const HIDDEN_NOTICES: &str = "hidden_notices";
/// Colours that replace those of a theme, per theme, as JSON:
/// {"nord": {"light": {"text": "#18181b", ...}, "dark": {...}}}. Missing ones
/// keep the theme's own. Older saves without the theme level count for the
/// theme in use.
pub const THEME_COLORS: &str = "theme_colors";
/// The theme the status page and panel use, one of THEMES. The colours in
/// THEME_COLORS go on top of it.
pub const THEME: &str = "theme";
/// "true" hides "Powered by AeroStatus" in the footer of the status page.
pub const HIDE_POWERED_BY: &str = "hide_powered_by";
/// The header HTML of the code themes takes the place of the top bar.
pub const REPLACE_HEADER: &str = "replace_header";
/// "true" keeps checks away from private addresses like 192.168.x.x and
/// localhost. Cloud metadata addresses are always blocked.
pub const BLOCK_PRIVATE_CHECKS: &str = "block_private_checks";
/// Proxies whose X-Forwarded-For is believed, one IP address or CIDR range
/// per line. Empty keeps the TRUSTED_PROXY_HOPS behaviour.
pub const TRUSTED_PROXIES: &str = "trusted_proxies";
/// Visitor statistics on the status page: "plausible", "umami", "matomo" or
/// "google", with the site's ID there and, for your own server, its address.
pub const ANALYTICS_PROVIDER: &str = "analytics_provider";
pub const ANALYTICS_ID: &str = "analytics_id";
pub const ANALYTICS_URL: &str = "analytics_url";
pub const ANALYTICS_PROVIDERS: [&str; 4] = ["plausible", "umami", "matomo", "google"];
/// "true" lets visitors subscribe to updates by email. Saved from the
/// Subscribers page, so it is not in KEYS.
pub const SUBSCRIBE_EMAIL: &str = "subscribe_email";
/// Which kinds of updates subscribers get, comma separated.
pub const SUBSCRIBE_EVENTS: &str = "subscribe_events";
pub const THEMES: [&str; 3] = ["default", "nord", "hampternom"];
pub const COLOR_TOKENS: [&str; 16] = [
    "background",
    "surface",
    "highlight",
    "field",
    "border",
    "text",
    "text_soft",
    "muted",
    "accent",
    "operational",
    "degraded",
    "down",
    "maintenance",
    "minor",
    "major",
    "critical",
];
/// The light accent colour of each theme, for emails.
pub fn theme_accent(theme: &str) -> &'static str {
    match theme {
        "nord" => "#5e81ac",
        "hampternom" => "#7c3aed",
        _ => "#1678c2",
    }
}

/// The changed colours of `theme` from the saved value, also in the older
/// format without the theme level.
pub fn theme_overrides(saved: &serde_json::Value, theme: &str) -> serde_json::Value {
    if saved.get("light").is_some() || saved.get("dark").is_some() {
        return saved.clone();
    }
    saved.get(theme).cloned().unwrap_or(serde_json::Value::Null)
}

pub const NOTICE_KINDS: [&str; 6] = [
    "down",
    "slow",
    "stale",
    "incidents",
    "maintenance_now",
    "maintenance_planned",
];

pub const KEYS: [&str; 28] = [
    SITE_NAME,
    SITE_DESCRIPTION,
    CONTACT_URL,
    COMPANY_NAME,
    COMPANY_URL,
    PUBLIC_URL,
    PRIMARY_COLOR,
    TIMEZONE,
    METRICS_RETENTION_DAYS,
    ACTIVITY_RETENTION_DAYS,
    DELIVERY_RETENTION_DAYS,
    DETAILS_RETENTION_DAYS,
    DOWN_AFTER_CHECKS,
    SLOW_CHECKS,
    SLOW_WINDOW,
    BACKUP_SCHEDULE,
    BACKUP_KEEP,
    BACKUP_BEFORE_UPDATE,
    HIDDEN_NOTICES,
    THEME,
    THEME_COLORS,
    HIDE_POWERED_BY,
    REPLACE_HEADER,
    BLOCK_PRIVATE_CHECKS,
    TRUSTED_PROXIES,
    ANALYTICS_PROVIDER,
    ANALYTICS_ID,
    ANALYTICS_URL,
];

/// The settings permission needed to change a key, one per tab in the panel.
pub fn permission_for(key: &str) -> &'static str {
    match key {
        PRIMARY_COLOR | HIDDEN_NOTICES | THEME | THEME_COLORS | HIDE_POWERED_BY
        | REPLACE_HEADER => "settings.appearance",
        TIMEZONE => "settings.time",
        METRICS_RETENTION_DAYS
        | ACTIVITY_RETENTION_DAYS
        | DELIVERY_RETENTION_DAYS
        | DETAILS_RETENTION_DAYS
        | DOWN_AFTER_CHECKS
        | BLOCK_PRIVATE_CHECKS
        | SLOW_CHECKS
        | SLOW_WINDOW => "settings.monitoring",
        BACKUP_SCHEDULE | BACKUP_KEEP | BACKUP_BEFORE_UPDATE => "system.backups",
        _ => "settings.general",
    }
}

/// Every permission that opens a part of the settings page except notifications.
pub const PAGE_PERMISSIONS: [&str; 7] = [
    "system.email",
    "settings.general",
    "settings.code",
    "settings.appearance",
    "settings.monitoring",
    "settings.docker",
    "settings.time",
];

/// Settings are read on almost every request, so the whole table is kept in
/// memory. `store` and every change through the panel clear it. Writers
/// outside the panel, like the update checker or the command line, show up
/// after at most `CACHE_FOR`.
struct Cached {
    loaded: Instant,
    values: Arc<HashMap<String, String>>,
}

static CACHE: RwLock<Option<Cached>> = RwLock::new(None);
const CACHE_FOR: std::time::Duration = std::time::Duration::from_secs(5);

/// Drops the cached settings, so the next read loads them again.
pub fn forget() {
    crate::status_pages::forget();
    if let Ok(mut cache) = CACHE.write() {
        *cache = None;
    }
}

async fn cached(db: &PgPool) -> anyhow::Result<Arc<HashMap<String, String>>> {
    if let Ok(cache) = CACHE.read() {
        if let Some(cached) = cache.as_ref() {
            if cached.loaded.elapsed() < CACHE_FOR {
                return Ok(cached.values.clone());
            }
        }
    }
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(db)
        .await?;
    let values = Arc::new(rows.into_iter().collect::<HashMap<_, _>>());
    if let Ok(mut cache) = CACHE.write() {
        *cache = Some(Cached {
            loaded: Instant::now(),
            values: values.clone(),
        });
    }
    Ok(values)
}

/// Saves one setting. An empty value removes it, so the default applies again.
pub async fn store<'e, E: sqlx::PgExecutor<'e>>(db: E, key: &str, value: &str) -> sqlx::Result<()> {
    forget();
    if value.is_empty() {
        sqlx::query("DELETE FROM settings WHERE key = $1")
            .bind(key)
            .execute(db)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(key)
        .bind(value)
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn all(db: &PgPool) -> anyhow::Result<HashMap<String, String>> {
    Ok((*cached(db).await?).clone())
}

/// The name shown when no site name is set.
pub const DEFAULT_SITE_NAME: &str = "AeroStatus";

/// The site name for emails and notifications.
pub async fn site_name(db: &PgPool) -> String {
    get(db, SITE_NAME)
        .await
        .ok()
        .flatten()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| DEFAULT_SITE_NAME.to_string())
}

/// One setting, from the cache.
pub async fn get(db: &PgPool, key: &str) -> anyhow::Result<Option<String>> {
    Ok(cached(db).await?.get(key).cloned())
}

/// The status page address without a trailing slash, when it is set.
pub async fn public_url(db: &PgPool) -> Option<String> {
    get(db, PUBLIC_URL).await.ok().flatten()
}

/// The hostname in an address, in lowercase.
pub fn host_of(url: &str) -> Option<String> {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_lowercase))
}

/// The kinds in a comma separated list of notices.
pub fn notice_list(text: &str) -> Vec<String> {
    text.split(',')
        .filter(|kind| !kind.is_empty())
        .map(str::to_string)
        .collect()
}

/// The calendar address token, when the calendar is turned on.
pub async fn calendar_token(db: &PgPool) -> Option<String> {
    get(db, CALENDAR_TOKEN).await.ok().flatten()
}

/// Whether the calendar shows services hidden from the status page.
pub async fn calendar_hidden(db: &PgPool) -> bool {
    get(db, CALENDAR_HIDDEN)
        .await
        .ok()
        .flatten()
        .is_some_and(|value| value == "true")
}

/// One IP address or CIDR range, like 10.0.0.0/8 or 2400:cb00::/32.
pub fn valid_proxy(entry: &str) -> bool {
    let (address, prefix) = match entry.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (entry, None),
    };
    let Ok(ip) = address.parse::<std::net::IpAddr>() else {
        return false;
    };
    let max = if ip.is_ipv4() { 32 } else { 128 };
    match prefix {
        None => true,
        Some(prefix) => prefix.parse::<u8>().is_ok_and(|bits| bits <= max),
    }
}

/// The trusted proxies, one per line.
pub async fn trusted_proxies(db: &PgPool) -> Vec<String> {
    get(db, TRUSTED_PROXIES)
        .await
        .ok()
        .flatten()
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// The site's timezone; UTC when unset or unreadable.
pub async fn timezone(db: &PgPool) -> Tz {
    match get(db, TIMEZONE).await {
        Ok(Some(name)) => name.parse().unwrap_or(Tz::UTC),
        _ => Tz::UTC,
    }
}

/// Retention from the panel, otherwise the METRICS_RETENTION_DAYS env value.
pub async fn retention_days(db: &PgPool, fallback: i32) -> i32 {
    match get(db, METRICS_RETENTION_DAYS).await {
        Ok(Some(value)) => value.parse().unwrap_or(fallback),
        _ => fallback,
    }
}

async fn days(db: &PgPool, key: &str, fallback: i32) -> i32 {
    match get(db, key).await {
        Ok(Some(value)) => value.parse().unwrap_or(fallback),
        _ => fallback,
    }
}

pub async fn activity_days(db: &PgPool) -> i32 {
    days(db, ACTIVITY_RETENTION_DAYS, DEFAULT_ACTIVITY_DAYS).await
}

pub async fn delivery_days(db: &PgPool) -> i32 {
    days(db, DELIVERY_RETENTION_DAYS, DEFAULT_DELIVERY_DAYS).await
}

pub async fn details_days(db: &PgPool) -> i32 {
    days(db, DETAILS_RETENTION_DAYS, DEFAULT_DETAILS_DAYS).await
}

pub async fn down_after_checks(db: &PgPool) -> i64 {
    match get(db, DOWN_AFTER_CHECKS).await {
        Ok(Some(value)) => value.parse().unwrap_or(DEFAULT_DOWN_AFTER_CHECKS),
        _ => DEFAULT_DOWN_AFTER_CHECKS,
    }
}

/// (slow checks, out of the last checks), with the slow count never above the window.
pub async fn slow_rule(db: &PgPool) -> (i64, i64) {
    let window = match get(db, SLOW_WINDOW).await {
        Ok(Some(value)) => value.parse().unwrap_or(DEFAULT_SLOW_WINDOW),
        _ => DEFAULT_SLOW_WINDOW,
    };
    let checks = match get(db, SLOW_CHECKS).await {
        Ok(Some(value)) => value.parse().unwrap_or(DEFAULT_SLOW_CHECKS),
        _ => DEFAULT_SLOW_CHECKS,
    };
    let window = window.max(1);
    (checks.clamp(1, window), window)
}

pub async fn backup_schedule(db: &PgPool) -> String {
    match get(db, BACKUP_SCHEDULE).await {
        Ok(Some(value)) => value,
        _ => DEFAULT_BACKUP_SCHEDULE.to_string(),
    }
}

pub async fn backup_keep(db: &PgPool) -> i64 {
    match get(db, BACKUP_KEEP).await {
        Ok(Some(value)) => value.parse().unwrap_or(DEFAULT_BACKUP_KEEP),
        _ => DEFAULT_BACKUP_KEEP,
    }
}

pub async fn backup_before_update(db: &PgPool) -> bool {
    !matches!(get(db, BACKUP_BEFORE_UPDATE).await, Ok(Some(value)) if value == "false")
}

pub fn today(tz: Tz) -> NaiveDate {
    Utc::now().with_timezone(&tz).date_naive()
}

/// Start of a local calendar day as a UTC instant. On a DST gap at midnight
/// the first valid moment after it is used.
pub fn start_of_day(date: NaiveDate, tz: Tz) -> DateTime<Utc> {
    let mut naive = date.and_hms_opt(0, 0, 0).unwrap();
    loop {
        match tz.from_local_datetime(&naive) {
            LocalResult::Single(moment) => return moment.with_timezone(&Utc),
            LocalResult::Ambiguous(first, _) => return first.with_timezone(&Utc),
            LocalResult::None => naive += Duration::minutes(15),
        }
    }
}

/// [start, end) of a local calendar day in UTC.
pub fn day_bounds(date: NaiveDate, tz: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
    (
        start_of_day(date, tz),
        start_of_day(date + Duration::days(1), tz),
    )
}

/// Reads "Block private addresses" and hands it to the check guard.
pub async fn apply_block_private(db: &PgPool) {
    let block = matches!(get(db, BLOCK_PRIVATE_CHECKS).await, Ok(Some(value)) if value == "true");
    crate::services::address_guard::set_block_private(block);
}

#[cfg(test)]
mod proxy_tests {
    use super::valid_proxy;

    #[test]
    fn proxies_are_addresses_or_ranges() {
        assert!(valid_proxy("10.0.0.1"));
        assert!(valid_proxy("173.245.48.0/20"));
        assert!(valid_proxy("2400:cb00::/32"));
        assert!(!valid_proxy("10.0.0.0/33"));
        assert!(!valid_proxy("example.com"));
        assert!(!valid_proxy("10.0.0/8"));
    }
}
