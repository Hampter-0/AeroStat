use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::Json;
use chrono_tz::Tz;
use serde::Serialize;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::routes::settings::{asset_versions, BRAND_ASSETS};
use crate::site_settings::{
    self, BACKUP_BEFORE_UPDATE, BACKUP_KEEP, BACKUP_SCHEDULE, COMPANY_NAME, COMPANY_URL,
    CONTACT_URL, DOWN_AFTER_CHECKS, METRICS_RETENTION_DAYS, PRIMARY_COLOR, PUBLIC_URL,
    SITE_DESCRIPTION, SITE_NAME, SLOW_CHECKS, SLOW_WINDOW, TIMEZONE, TRUSTED_PROXIES,
};
use crate::state::AppState;

const PERMISSION: &str = "settings";
const MAX_ASSET_BYTES: usize = 1024 * 1024;
const ALLOWED_TYPES: [&str; 6] = [
    "image/png",
    "image/jpeg",
    "image/svg+xml",
    "image/webp",
    "image/gif",
    "image/x-icon",
];

#[derive(Serialize)]
pub struct Defaults {
    timezone: &'static str,
    metrics_retention_days: i32,
    activity_retention_days: i32,
    delivery_retention_days: i32,
    details_retention_days: i32,
    down_after_checks: i64,
    slow_checks: i64,
    slow_window: i64,
}

#[derive(Serialize)]
pub struct ManageSettings {
    values: HashMap<String, Option<String>>,
    defaults: Defaults,
    logo_version: Option<i64>,
    favicon_version: Option<i64>,
}

/// The changed colours of one theme: {"light": {...}, "dark": {...}} with
/// known colours as #rrggbb. Empty modes are left out.
fn clean_theme_colors(
    modes: &serde_json::Value,
) -> Result<serde_json::Map<String, serde_json::Value>, ApiError> {
    let mut cleaned = serde_json::Map::new();
    for mode in ["light", "dark"] {
        let mut colors = serde_json::Map::new();
        if let Some(given) = modes.get(mode).and_then(|v| v.as_object()) {
            for (token, color) in given {
                if !site_settings::COLOR_TOKENS.contains(&token.as_str()) {
                    return Err(ApiError::BadRequest(format!("Unknown colour: {token}")));
                }
                let text = color.as_str().unwrap_or("");
                if text.is_empty() {
                    continue;
                }
                let hex = text.strip_prefix('#').unwrap_or("");
                if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(ApiError::BadRequest(format!(
                        "{token} must look like #1678c2"
                    )));
                }
                colors.insert(token.clone(), serde_json::json!(text.to_lowercase()));
            }
        }
        if !colors.is_empty() {
            cleaned.insert(mode.to_string(), serde_json::Value::Object(colors));
        }
    }
    Ok(cleaned)
}

fn days_between(value: &str, min: i32, max: i32, what: &str) -> Result<(), ApiError> {
    let days: i32 = value
        .parse()
        .map_err(|_| ApiError::BadRequest(format!("{what} must be kept a whole number of days")))?;
    if !(min..=max).contains(&days) {
        return Err(ApiError::BadRequest(format!(
            "{what} must be kept between {min} and {max} days"
        )));
    }
    Ok(())
}

pub(super) fn validate(key: &str, value: &str) -> Result<String, ApiError> {
    let value = value.trim();
    match key {
        SITE_NAME => {
            if value.chars().count() > 60 {
                return Err(ApiError::BadRequest(
                    "Site name can be at most 60 characters".into(),
                ));
            }
        }
        SITE_DESCRIPTION => {
            if value.chars().count() > 200 {
                return Err(ApiError::BadRequest(
                    "Description can be at most 200 characters".into(),
                ));
            }
        }
        CONTACT_URL => {
            let ok = reqwest::Url::parse(value)
                .map(|url| matches!(url.scheme(), "http" | "https" | "mailto"))
                .unwrap_or(false);
            if !ok {
                return Err(ApiError::BadRequest(
                    "Contact link must be a full https:// URL or a mailto: address".into(),
                ));
            }
        }
        COMPANY_NAME => {
            if value.chars().count() > 60 {
                return Err(ApiError::BadRequest(
                    "Company name can be at most 60 characters".into(),
                ));
            }
        }
        COMPANY_URL => {
            let ok = reqwest::Url::parse(value)
                .map(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
                .unwrap_or(false);
            if !ok {
                return Err(ApiError::BadRequest(
                    "Company website must be a full URL like https://example.com".into(),
                ));
            }
        }
        site_settings::ANALYTICS_PROVIDER => {
            if !site_settings::ANALYTICS_PROVIDERS.contains(&value) {
                return Err(ApiError::BadRequest(format!(
                    "Unknown analytics provider: {value}"
                )));
            }
            return Ok(value.to_string());
        }
        site_settings::ANALYTICS_ID => {
            let ok = value.len() <= 100
                && value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
            if !ok {
                return Err(ApiError::BadRequest(
                    "The analytics ID can have letters, numbers, dots, - and _".into(),
                ));
            }
            return Ok(value.to_string());
        }
        site_settings::ANALYTICS_URL => {
            let ok = value.len() <= 300
                && !value.contains(['"', '\'', '<', '>', ' '])
                && reqwest::Url::parse(value)
                    .map(|url| url.scheme() == "https" && url.host_str().is_some())
                    .unwrap_or(false);
            if !ok {
                return Err(ApiError::BadRequest(
                    "The analytics address must be a full https:// URL".into(),
                ));
            }
            return Ok(value.to_string());
        }
        TRUSTED_PROXIES => {
            let mut entries: Vec<String> = Vec::new();
            for entry in value
                .split(|c: char| c == ',' || c.is_whitespace())
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
            {
                if !site_settings::valid_proxy(entry) {
                    return Err(ApiError::BadRequest(format!(
                        "{entry} is not an IP address or range like 10.0.0.0/8"
                    )));
                }
                if !entries.iter().any(|known| known == entry) {
                    entries.push(entry.to_string());
                }
            }
            if entries.len() > 200 {
                return Err(ApiError::BadRequest(
                    "Add at most 200 trusted proxies".into(),
                ));
            }
            return Ok(entries.join("\n"));
        }
        PUBLIC_URL => {
            let ok = reqwest::Url::parse(value)
                .map(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
                .unwrap_or(false);
            if !ok {
                return Err(ApiError::BadRequest(
                    "Status page address must be a full URL like https://status.example.com".into(),
                ));
            }
            return Ok(value.trim_end_matches('/').to_string());
        }
        PRIMARY_COLOR => {
            let hex = value.strip_prefix('#').unwrap_or("");
            if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ApiError::BadRequest(
                    "Accent color must look like #1678c2".into(),
                ));
            }
            return Ok(value.to_lowercase());
        }
        TIMEZONE => {
            if value.parse::<Tz>().is_err() {
                return Err(ApiError::BadRequest(format!("Unknown timezone: {value}")));
            }
        }
        METRICS_RETENTION_DAYS => {
            let days: i32 = value.parse().map_err(|_| {
                ApiError::BadRequest("Retention must be a whole number of days".into())
            })?;
            if !(7..=3650).contains(&days) {
                return Err(ApiError::BadRequest(
                    "Retention must be between 7 and 3650 days".into(),
                ));
            }
        }
        site_settings::ACTIVITY_RETENTION_DAYS => days_between(value, 7, 3650, "The activity log")?,
        site_settings::DELIVERY_RETENTION_DAYS => days_between(value, 1, 365, "Deliveries")?,
        site_settings::DETAILS_RETENTION_DAYS => days_between(value, 1, 90, "Check details")?,
        DOWN_AFTER_CHECKS => {
            let checks: i64 = value
                .parse()
                .map_err(|_| ApiError::BadRequest("Failed checks must be a whole number".into()))?;
            if !(1..=10).contains(&checks) {
                return Err(ApiError::BadRequest(
                    "Failed checks must be between 1 and 10".into(),
                ));
            }
        }
        SLOW_CHECKS => {
            let checks: i64 = value
                .parse()
                .map_err(|_| ApiError::BadRequest("Slow checks must be a whole number".into()))?;
            if !(1..=10).contains(&checks) {
                return Err(ApiError::BadRequest(
                    "Slow checks must be between 1 and 10".into(),
                ));
            }
        }
        SLOW_WINDOW => {
            let window: i64 = value.parse().map_err(|_| {
                ApiError::BadRequest(
                    "The number of checks to look at must be a whole number".into(),
                )
            })?;
            if !(1..=20).contains(&window) {
                return Err(ApiError::BadRequest(
                    "Look at between 1 and 20 checks".into(),
                ));
            }
        }
        BACKUP_SCHEDULE => {
            if !matches!(value, "off" | "daily" | "weekly") {
                return Err(ApiError::BadRequest(
                    "The schedule must be off, daily or weekly".into(),
                ));
            }
        }
        BACKUP_KEEP => {
            let keep: i64 = value.parse().map_err(|_| {
                ApiError::BadRequest("Backups to keep must be a whole number".into())
            })?;
            if !(1..=365).contains(&keep) {
                return Err(ApiError::BadRequest(
                    "Keep between 1 and 365 backups".into(),
                ));
            }
        }
        site_settings::REPLACE_HEADER => {
            if value != "true" {
                return Err(ApiError::BadRequest("This is either on or off".into()));
            }
            return Ok(value.to_string());
        }
        site_settings::HIDE_POWERED_BY => {
            if value != "true" {
                return Err(ApiError::BadRequest(
                    "Hide powered by is either on or off".into(),
                ));
            }
            return Ok(value.to_string());
        }
        site_settings::BLOCK_PRIVATE_CHECKS => {
            if value != "true" {
                return Err(ApiError::BadRequest(
                    "Block private addresses is either on or off".into(),
                ));
            }
            return Ok(value.to_string());
        }
        site_settings::THEME => {
            if !site_settings::THEMES.contains(&value) {
                return Err(ApiError::BadRequest(format!("Unknown theme: {value}")));
            }
            return Ok(value.to_string());
        }
        site_settings::THEME_COLORS => {
            let parsed: serde_json::Value = serde_json::from_str(value)
                .map_err(|_| ApiError::BadRequest("Colours must be JSON".into()))?;
            let Some(themes) = parsed.as_object() else {
                return Err(ApiError::BadRequest("Colours must be a JSON object".into()));
            };
            let mut cleaned = serde_json::Map::new();
            for (theme, modes) in themes {
                if !site_settings::THEMES.contains(&theme.as_str()) {
                    return Err(ApiError::BadRequest(format!("Unknown theme: {theme}")));
                }
                let modes = clean_theme_colors(modes)?;
                if !modes.is_empty() {
                    cleaned.insert(theme.clone(), serde_json::Value::Object(modes));
                }
            }
            return Ok(serde_json::Value::Object(cleaned).to_string());
        }
        site_settings::HIDDEN_NOTICES => {
            let mut kinds: Vec<&str> = Vec::new();
            for kind in value
                .split(',')
                .map(str::trim)
                .filter(|kind| !kind.is_empty())
            {
                if !site_settings::NOTICE_KINDS.contains(&kind) {
                    return Err(ApiError::BadRequest(format!("Unknown notice: {kind}")));
                }
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            return Ok(kinds.join(","));
        }
        BACKUP_BEFORE_UPDATE => {
            if !matches!(value, "true" | "false") {
                return Err(ApiError::BadRequest(
                    "Backup before update must be true or false".into(),
                ));
            }
        }
        _ => return Err(ApiError::BadRequest(format!("Unknown setting: {key}"))),
    }
    Ok(value.to_string())
}

pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<ManageSettings>, ApiError> {
    if !site_settings::PAGE_PERMISSIONS
        .iter()
        .any(|permission| user.has(permission))
    {
        return Err(ApiError::Forbidden);
    }
    let stored = site_settings::all(&state.db).await?;
    let mut values = HashMap::new();
    for key in site_settings::KEYS {
        values.insert(key.to_string(), stored.get(key).cloned());
    }
    let versions = asset_versions(&state.db, &crate::status_pages::Scope::Main, true).await?;
    let (logo_version, favicon_version) = (versions.logo, versions.favicon);

    Ok(Json(ManageSettings {
        values,
        defaults: Defaults {
            timezone: "UTC",
            metrics_retention_days: state.default_retention_days,
            activity_retention_days: site_settings::DEFAULT_ACTIVITY_DAYS,
            delivery_retention_days: site_settings::DEFAULT_DELIVERY_DAYS,
            details_retention_days: site_settings::DEFAULT_DETAILS_DAYS,
            down_after_checks: site_settings::DEFAULT_DOWN_AFTER_CHECKS,
            slow_checks: site_settings::DEFAULT_SLOW_CHECKS,
            slow_window: site_settings::DEFAULT_SLOW_WINDOW,
        },
        logo_version,
        favicon_version,
    }))
}

/// The panel only works on the main address, so that can't be the domain of
/// an extra status page.
async fn check_not_a_page(db: &sqlx::PgPool, url: Option<&str>) -> Result<(), ApiError> {
    let Some(host) = url.and_then(site_settings::host_of) else {
        return Ok(());
    };
    for scope in crate::status_pages::Scope::all(db).await? {
        if let Some(page) = scope.page() {
            if page.domain.as_deref() == Some(host.as_str()) {
                return Err(ApiError::BadRequest(format!(
                    "{host} is the domain of the status page {}",
                    page.name
                )));
            }
        }
    }
    Ok(())
}

/// Saves the given keys. An empty value or null removes the setting, so the
/// .env value or the built-in default applies again.
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<HashMap<String, Option<String>>>,
) -> Result<StatusCode, ApiError> {
    let mut changes: Vec<(String, Option<String>)> = Vec::new();
    for (key, value) in body {
        if !site_settings::KEYS.contains(&key.as_str()) {
            return Err(ApiError::BadRequest(format!("Unknown setting: {key}")));
        }
        user.require(site_settings::permission_for(&key))?;
        // Reset links and passkeys use this address, so only admins may move it.
        if key == TRUSTED_PROXIES && !user.is_admin {
            return Err(ApiError::BadRequest(
                "Only an admin can change the trusted proxies, because sign-in limits use the visitor's IP address".into(),
            ));
        }
        if key == PUBLIC_URL && !user.is_admin {
            return Err(ApiError::BadRequest(
                "Only an admin can change the status page address, because sign-in links and passkeys use it".into(),
            ));
        }
        let cleaned = match value
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            Some(v) => Some(validate(&key, &v)?),
            None => None,
        };
        if key == PUBLIC_URL {
            check_not_a_page(&state.db, cleaned.as_deref()).await?;
        }
        changes.push((key, cleaned));
    }

    let old_tz = site_settings::timezone(&state.db).await;
    let old_values = site_settings::all(&state.db).await?;
    let mut changed: Vec<String> = Vec::new();
    let mut details = serde_json::Map::new();
    for (key, value) in &changes {
        let old = old_values.get(key);
        if old != value.as_ref() {
            changed.push(key.replace('_', " "));
            details.insert(key.clone(), serde_json::json!({ "from": old, "to": value }));
        }
    }
    changed.sort();

    let mut tx = state.db.begin().await?;
    for (key, value) in &changes {
        site_settings::store(&mut *tx, key, value.as_deref().unwrap_or("")).await?;
    }
    tx.commit().await?;
    crate::site_settings::forget();
    site_settings::apply_block_private(&state.db).await;

    if !changed.is_empty() {
        let details = Some(serde_json::json!({ "changes": details }));
        activity::record(
            &state.db,
            &user,
            PERMISSION,
            "changed",
            None,
            &changed.join(", "),
            details,
        )
        .await;
    }

    // Day bars are per local day, so a new timezone means recomputing them.
    if site_settings::timezone(&state.db).await != old_tz {
        let db = state.db.clone();
        let redis = state.redis.clone();
        tokio::spawn(async move {
            if let Err(e) = crate::db::backfill(&db, &redis, false).await {
                tracing::error!("Backfill after timezone change failed: {e}");
            }
        });
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn upload_asset(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    user.require("settings.appearance")?;
    if !BRAND_ASSETS.contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let details = save_asset(&state.db, &name, &headers, &body).await?;
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "uploaded a new",
        None,
        &name,
        Some(details),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Checks and stores a logo or favicon. Returns what goes in the activity log.
pub(super) async fn save_asset(
    db: &sqlx::PgPool,
    name: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<serde_json::Value, ApiError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or("").trim().to_lowercase())
        .unwrap_or_default();
    let content_type = if content_type == "image/vnd.microsoft.icon" {
        "image/x-icon".to_string()
    } else {
        content_type
    };
    if !ALLOWED_TYPES.contains(&content_type.as_str()) {
        return Err(ApiError::BadRequest(
            "Upload a PNG, JPG, SVG, WebP, GIF or ICO image".into(),
        ));
    }
    if body.is_empty() {
        return Err(ApiError::BadRequest("The file is empty".into()));
    }
    if body.len() > MAX_ASSET_BYTES {
        return Err(ApiError::BadRequest("The file can be at most 1 MB".into()));
    }

    sqlx::query(
        r#"
        INSERT INTO brand_assets (name, content_type, data) VALUES ($1, $2, $3)
        ON CONFLICT (name) DO UPDATE SET content_type = EXCLUDED.content_type, data = EXCLUDED.data, updated_at = now()
        "#,
    )
    .bind(name)
    .bind(&content_type)
    .bind(body.as_ref())
    .execute(db)
    .await?;
    Ok(serde_json::json!({ "content_type": content_type, "bytes": body.len() }))
}

pub async fn delete_asset(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    user.require("settings.appearance")?;
    if !BRAND_ASSETS.contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let deleted = sqlx::query("DELETE FROM brand_assets WHERE name = $1")
        .bind(&name)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted > 0 {
        activity::record(
            &state.db,
            &user,
            PERMISSION,
            "removed the",
            None,
            &name,
            None,
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}
