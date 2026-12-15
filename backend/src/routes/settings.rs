use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use sqlx::PgPool;

use crate::error::ApiError;
use crate::site_settings;
use crate::state::AppState;

pub const BRAND_ASSETS: [&str; 2] = ["logo", "favicon"];

#[derive(Serialize)]
pub struct PublicSettings {
    site_name: Option<String>,
    site_description: Option<String>,
    contact_url: Option<String>,
    company_name: Option<String>,
    company_url: Option<String>,
    primary_color: Option<String>,
    timezone: String,
    /// Notices the status page leaves out.
    hidden_notices: Vec<String>,
    hide_powered_by: bool,
    private_page: bool,
    /// Colours that replace the built-in ones, per light and dark mode.
    theme: String,
    theme_colors: serde_json::Value,
    custom_css: Option<String>,
    custom_header: Option<String>,
    custom_footer: Option<String>,
    custom_js: Option<String>,
    /// Code from the themes that are on for the panel.
    panel_css: Option<String>,
    panel_header: Option<String>,
    panel_footer: Option<String>,
    panel_js: Option<String>,
    logo_version: Option<i64>,
    favicon_version: Option<i64>,
    /// Visitors can subscribe to updates by email.
    subscribe_email: bool,
    /// The header HTML of the code themes takes the place of the top bar.
    replace_header: bool,
    analytics: Option<Analytics>,
}

/// Visitor statistics: which tool, the site's ID there and the address of
/// your own server when it is not the tool's cloud.
#[derive(Serialize)]
pub struct Analytics {
    provider: String,
    id: String,
    url: Option<String>,
}

fn analytics(values: &mut std::collections::HashMap<String, String>) -> Option<Analytics> {
    let provider = values.remove(site_settings::ANALYTICS_PROVIDER)?;
    let id = values.remove(site_settings::ANALYTICS_ID)?;
    let url = values.remove(site_settings::ANALYTICS_URL);
    if !site_settings::ANALYTICS_PROVIDERS.contains(&provider.as_str()) {
        return None;
    }
    if matches!(provider.as_str(), "umami" | "matomo") && url.is_none() {
        return None;
    }
    Some(Analytics { provider, id, url })
}

#[derive(Default)]
pub struct AssetVersions {
    pub logo: Option<i64>,
    pub favicon: Option<i64>,
}

/// Version per uploaded asset (its update time), so the frontend can bust caches.
pub async fn asset_versions(db: &PgPool) -> Result<AssetVersions, ApiError> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT name, EXTRACT(EPOCH FROM updated_at)::bigint FROM brand_assets")
            .fetch_all(db)
            .await?;
    let mut versions = AssetVersions::default();
    for (name, version) in rows {
        match name.as_str() {
            "logo" => versions.logo = Some(version),
            "favicon" => versions.favicon = Some(version),
            _ => {}
        }
    }
    Ok(versions)
}

pub async fn get(State(state): State<AppState>) -> Result<Json<PublicSettings>, ApiError> {
    let mut values = site_settings::all(&state.db).await?;
    let tz = site_settings::timezone(&state.db).await;
    let versions = asset_versions(&state.db).await?;
    let (logo_version, favicon_version) = (versions.logo, versions.favicon);
    let code = crate::routes::manage::code_themes::active(&state.db).await;
    let some = |text: String| Some(text).filter(|text| !text.trim().is_empty());

    Ok(Json(PublicSettings {
        site_name: values.remove(site_settings::SITE_NAME),
        site_description: values.remove(site_settings::SITE_DESCRIPTION),
        contact_url: values.remove(site_settings::CONTACT_URL),
        company_name: values.remove(site_settings::COMPANY_NAME),
        company_url: values.remove(site_settings::COMPANY_URL),
        primary_color: values.remove(site_settings::PRIMARY_COLOR),
        timezone: tz.name().to_string(),
        hide_powered_by: values
            .remove(site_settings::HIDE_POWERED_BY)
            .is_some_and(|value| value == "true"),
        private_page: crate::page_access::is_private(&state.db).await,
        hidden_notices: values
            .remove(site_settings::HIDDEN_NOTICES)
            .map(|text| {
                text.split(',')
                    .filter(|kind| !kind.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        theme: values
            .remove(site_settings::THEME)
            .unwrap_or_else(|| "default".to_string()),
        theme_colors: values
            .remove(site_settings::THEME_COLORS)
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(serde_json::Value::Null),
        custom_css: some(code.status.css),
        custom_header: some(code.status.header),
        custom_footer: some(code.status.footer),
        custom_js: some(code.status.js),
        panel_css: some(code.panel.css),
        panel_header: some(code.panel.header),
        panel_footer: some(code.panel.footer),
        panel_js: some(code.panel.js),
        logo_version,
        favicon_version,
        subscribe_email: crate::subscribers::available(&state.db).await,
        replace_header: values
            .remove(site_settings::REPLACE_HEADER)
            .is_some_and(|value| value == "true"),
        analytics: analytics(&mut values),
    }))
}

#[derive(Serialize)]
pub struct TrustedProxies {
    proxies: Vec<String>,
}

/// For the frontend server, which works out the visitor's IP address.
pub async fn trusted_proxies(State(state): State<AppState>) -> Json<TrustedProxies> {
    Json(TrustedProxies {
        proxies: site_settings::trusted_proxies(&state.db).await,
    })
}

pub async fn brand_asset(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Response, ApiError> {
    if !BRAND_ASSETS.contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT content_type, data FROM brand_assets WHERE name = $1")
            .bind(&name)
            .fetch_optional(&state.db)
            .await?;
    let (content_type, data) = row.ok_or(ApiError::NotFound)?;

    // Uploaded SVGs could contain scripts; the sandbox CSP keeps them inert
    // even when the file is opened directly.
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=300".to_string()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; sandbox".to_string(),
            ),
        ],
        Body::from(data),
    )
        .into_response())
}

const DEFAULT_LOGO: &[u8] = include_bytes!("../default_logo.svg");
/// Logos in emails are drawn at this height, sharp on high-DPI screens.
const EMAIL_LOGO_HEIGHT: u32 = 150;

/// An SVG as PNG, for mail apps that don't show SVG.
fn svg_to_png(data: &[u8]) -> anyhow::Result<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_data(data, &resvg::usvg::Options::default())?;
    let size = tree.size();
    let scale = EMAIL_LOGO_HEIGHT as f32 / size.height();
    let width = (size.width() * scale).ceil().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width.min(2000), EMAIL_LOGO_HEIGHT)
        .ok_or_else(|| anyhow::anyhow!("The logo has no size"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap.encode_png()?)
}

/// The email logo with its content type: the uploaded one, as PNG when it is
/// an SVG, or the AeroStat logo when none is uploaded.
pub async fn email_logo_bytes(db: &sqlx::PgPool) -> anyhow::Result<(String, Vec<u8>)> {
    let row: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT content_type, data FROM brand_assets WHERE name = 'logo'")
            .fetch_optional(db)
            .await?;
    Ok(match row {
        Some((content_type, data)) if content_type != "image/svg+xml" => (content_type, data),
        Some((_, data)) => ("image/png".to_string(), svg_to_png(&data)?),
        None => ("image/png".to_string(), svg_to_png(DEFAULT_LOGO)?),
    })
}

/// The logo for emails: the uploaded one, as PNG when it is an SVG, or the
/// AeroStat logo when none is uploaded.
pub async fn email_logo(State(state): State<AppState>) -> Result<Response, ApiError> {
    let (content_type, bytes) = email_logo_bytes(&state.db)
        .await
        .map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=86400".to_string()),
        ],
        bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_logo_becomes_png() {
        let png = super::svg_to_png(super::DEFAULT_LOGO).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
