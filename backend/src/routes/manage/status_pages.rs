//! The Status pages section: extra pages next to the main one, each with its
//! own services, look and address.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;

use super::settings::{save_asset, validate};
use crate::activity;
use crate::auth::{hash_password, CurrentUser};
use crate::error::ApiError;
use crate::page_access::check_password;
use crate::routes::settings::{asset_versions, BRAND_ASSETS};
use crate::site_settings;
use crate::state::AppState;
use crate::status_pages::Scope;

const CATEGORY: &str = "status_pages";
const MAX_SLUG: usize = 50;

#[derive(Serialize)]
pub struct PageRow {
    id: i64,
    name: String,
    slug: String,
    domain: Option<String>,
    /// Where visitors find it. None while the status page address is not set.
    address: Option<String>,
    private: bool,
    services: usize,
    subscribers: i64,
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<PageRow>>, ApiError> {
    user.require("status_pages.view")?;
    let counts: Vec<(Option<i64>, i64)> = sqlx::query_as(
        "SELECT page_id, COUNT(*) FROM subscribers WHERE confirmed_at IS NOT NULL GROUP BY page_id",
    )
    .fetch_all(&state.db)
    .await?;
    let mut rows = Vec::new();
    for scope in Scope::all(&state.db).await? {
        let Some(page) = scope.page() else {
            continue;
        };
        rows.push(PageRow {
            id: page.id,
            name: page.name.clone(),
            slug: page.slug.clone(),
            domain: page.domain.clone(),
            address: scope.address(&state.db).await,
            private: page.is_private(),
            services: scope
                .services(&state.db)
                .await?
                .map(|ids| ids.len())
                .unwrap_or(0),
            subscribers: counts
                .iter()
                .find(|(id, _)| *id == Some(page.id))
                .map(|(_, count)| *count)
                .unwrap_or(0),
        });
    }
    Ok(Json(rows))
}

#[derive(Serialize)]
pub struct PageDetail {
    id: i64,
    name: String,
    slug: String,
    domain: Option<String>,
    address: Option<String>,
    description: Option<String>,
    contact_url: Option<String>,
    theme: Option<String>,
    primary_color: Option<String>,
    hidden_notices: Vec<String>,
    subscribe_email: bool,
    private: bool,
    has_password: bool,
    services: Vec<String>,
    /// Only its own files, not those of the main page it falls back to.
    logo_version: Option<i64>,
    favicon_version: Option<i64>,
}

async fn find(db: &PgPool, id: i64) -> Result<Scope, ApiError> {
    Scope::all(db)
        .await?
        .into_iter()
        .find(|scope| scope.page_id() == Some(id))
        .ok_or(ApiError::NotFound)
}

pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<PageDetail>, ApiError> {
    user.require("status_pages.view")?;
    let scope = find(&state.db, id).await?;
    let page = scope.page().ok_or(ApiError::NotFound)?;
    let mut services: Vec<String> = scope
        .services(&state.db)
        .await?
        .map(|ids| ids.iter().cloned().collect())
        .unwrap_or_default();
    services.sort();
    let versions = asset_versions(&state.db, &scope, false).await?;
    Ok(Json(PageDetail {
        id: page.id,
        name: page.name.clone(),
        slug: page.slug.clone(),
        domain: page.domain.clone(),
        address: scope.address(&state.db).await,
        description: page.description.clone(),
        contact_url: page.contact_url.clone(),
        theme: page.theme.clone(),
        primary_color: page.primary_color.clone(),
        hidden_notices: site_settings::notice_list(&page.hidden_notices),
        subscribe_email: page.subscribe_email,
        private: page.private,
        has_password: page.password_hash.is_some(),
        services,
        logo_version: versions.logo,
        favicon_version: versions.favicon,
    }))
}

#[derive(Deserialize)]
pub struct PageBody {
    name: String,
    /// Empty makes one from the name.
    #[serde(default)]
    slug: String,
    #[serde(default)]
    domain: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    contact_url: String,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    primary_color: String,
    #[serde(default)]
    hidden_notices: Vec<String>,
    #[serde(default)]
    subscribe_email: bool,
    #[serde(default)]
    private: bool,
    /// Empty keeps the saved one.
    #[serde(default)]
    password: String,
    /// Left out keeps them as they are.
    services: Option<Vec<String>>,
}

struct CleanPage {
    name: String,
    slug: String,
    domain: Option<String>,
    description: Option<String>,
    contact_url: Option<String>,
    theme: Option<String>,
    primary_color: Option<String>,
    hidden_notices: String,
}

/// Lowercase letters, numbers and single dashes.
fn slug_from(text: &str) -> String {
    let mut slug = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= MAX_SLUG {
            break;
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// A hostname, also when it is pasted as a full address.
fn clean_domain(text: &str) -> Result<Option<String>, ApiError> {
    let lower = text.trim().to_lowercase();
    if lower.is_empty() {
        return Ok(None);
    }
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower)
        .trim_end_matches('/');
    let label_ok = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    if host.len() > 253 || !host.contains('.') || !host.split('.').all(label_ok) {
        return Err(ApiError::BadRequest(
            "Enter only the domain, like status.example.com".into(),
        ));
    }
    Ok(Some(host.to_string()))
}

fn optional(key: &str, value: &str) -> Result<Option<String>, ApiError> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    validate(key, value).map(Some)
}

async fn clean(db: &PgPool, body: &PageBody) -> Result<CleanPage, ApiError> {
    let name = optional(site_settings::SITE_NAME, &body.name)?
        .ok_or_else(|| ApiError::BadRequest("Give the page a name".into()))?;
    let typed = body.slug.trim();
    let slug = if typed.is_empty() {
        slug_from(&name)
    } else {
        slug_from(typed)
    };
    if slug.is_empty() || (!typed.is_empty() && slug != typed.to_lowercase()) {
        return Err(ApiError::BadRequest(format!(
            "The path can have up to {MAX_SLUG} letters, numbers and dashes"
        )));
    }
    let domain = clean_domain(&body.domain)?;
    if let (Some(domain), Some(main)) = (&domain, site_settings::public_url(db).await) {
        // The panel only works on the main address, so losing it to an extra
        // page would lock everyone out.
        if site_settings::host_of(&main).as_deref() == Some(domain.as_str()) {
            return Err(ApiError::BadRequest(
                "This is the address of your main status page. Give this page another domain."
                    .into(),
            ));
        }
    }
    Ok(CleanPage {
        name,
        slug,
        domain,
        description: optional(site_settings::SITE_DESCRIPTION, &body.description)?,
        contact_url: optional(site_settings::CONTACT_URL, &body.contact_url)?,
        theme: optional(site_settings::THEME, &body.theme)?,
        primary_color: optional(site_settings::PRIMARY_COLOR, &body.primary_color)?,
        hidden_notices: optional(
            site_settings::HIDDEN_NOTICES,
            &body.hidden_notices.join(","),
        )?
        .unwrap_or_default(),
    })
}

/// Another page already has the path or domain.
fn taken(error: sqlx::Error) -> ApiError {
    let constraint = error
        .as_database_error()
        .and_then(|e| e.constraint())
        .map(str::to_string);
    match constraint.as_deref() {
        Some("status_pages_slug_key") => {
            ApiError::Conflict("Another status page already uses this path".into())
        }
        Some("status_pages_domain_key") => {
            ApiError::Conflict("Another status page already uses this domain".into())
        }
        _ => error.into(),
    }
}

/// The hash of a new password with a new cookie key, or None to keep the old.
async fn new_password(
    body: &PageBody,
    has_password: bool,
) -> Result<Option<(String, String)>, ApiError> {
    check_password(&body.password, body.private && !has_password)?;
    if body.password.is_empty() {
        return Ok(None);
    }
    let hash = hash_password(body.password.clone())
        .await
        .map_err(ApiError::Internal)?;
    let key = crate::secrets::base64(&crate::secrets::random_bytes(32));
    Ok(Some((hash, key)))
}

async fn set_services(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: i64,
    services: Option<&[String]>,
) -> Result<(), ApiError> {
    let Some(services) = services else {
        return Ok(());
    };
    sqlx::query("DELETE FROM status_page_services WHERE page_id = $1 AND service_id <> ALL($2)")
        .bind(id)
        .bind(services)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO status_page_services (page_id, service_id) SELECT $1, id FROM services WHERE id = ANY($2) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(services)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn service_names(db: &PgPool, id: i64) -> Result<Vec<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT s.name FROM services s JOIN status_page_services sp ON sp.service_id = s.id WHERE sp.page_id = $1 ORDER BY s.name",
    )
    .bind(id)
    .fetch_all(db)
    .await?)
}

#[derive(Serialize)]
pub struct Created {
    id: i64,
}

pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<PageBody>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    user.require("status_pages.create")?;
    let page = clean(&state.db, &body).await?;
    let (hash, key) = new_password(&body, false).await?.unzip();
    let mut tx = state.db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO status_pages (name, slug, domain, description, contact_url, theme, primary_color,
            hidden_notices, subscribe_email, private, password_hash, page_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        RETURNING id
        "#,
    )
    .bind(&page.name)
    .bind(&page.slug)
    .bind(&page.domain)
    .bind(&page.description)
    .bind(&page.contact_url)
    .bind(&page.theme)
    .bind(&page.primary_color)
    .bind(&page.hidden_notices)
    .bind(body.subscribe_email)
    .bind(body.private)
    .bind(hash)
    .bind(key)
    .fetch_one(&mut *tx)
    .await
    .map_err(taken)?;
    set_services(&mut tx, id, body.services.as_deref()).await?;
    tx.commit().await?;
    crate::status_pages::forget();

    let details =
        activity::created(activity::snapshot(&state.db, "status_pages", &id.to_string()).await);
    activity::record(
        &state.db,
        &user,
        CATEGORY,
        "added status page",
        Some(id.to_string()),
        &page.name,
        details,
    )
    .await;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<PageBody>,
) -> Result<StatusCode, ApiError> {
    user.require("status_pages.edit")?;
    let has_password: bool =
        sqlx::query_scalar("SELECT password_hash IS NOT NULL FROM status_pages WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let page = clean(&state.db, &body).await?;
    let (hash, key) = new_password(&body, has_password).await?.unzip();
    let changed_password = hash.is_some();
    let before = activity::snapshot(&state.db, "status_pages", &id.to_string()).await;
    let services_before = service_names(&state.db, id).await?;

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        UPDATE status_pages SET name = $2, slug = $3, domain = $4, description = $5, contact_url = $6,
            theme = $7, primary_color = $8, hidden_notices = $9, subscribe_email = $10, private = $11,
            password_hash = COALESCE($12, password_hash), page_key = COALESCE($13, page_key)
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(&page.name)
    .bind(&page.slug)
    .bind(&page.domain)
    .bind(&page.description)
    .bind(&page.contact_url)
    .bind(&page.theme)
    .bind(&page.primary_color)
    .bind(&page.hidden_notices)
    .bind(body.subscribe_email)
    .bind(body.private)
    .bind(hash)
    .bind(key)
    .execute(&mut *tx)
    .await
    .map_err(taken)?;
    set_services(&mut tx, id, body.services.as_deref()).await?;
    tx.commit().await?;
    crate::status_pages::forget();

    let after = activity::snapshot(&state.db, "status_pages", &id.to_string()).await;
    let mut details = activity::changes(before, after);
    let services_after = service_names(&state.db, id).await?;
    if services_before != services_after {
        let all = details.get_or_insert_with(|| json!({ "changes": {} }));
        all["changes"]["services"] = json!({ "from": services_before, "to": services_after });
    }
    if changed_password {
        let all = details.get_or_insert_with(|| json!({ "changes": {} }));
        all["changes"]["password"] = json!({ "from": null, "to": "changed" });
    }
    if details.is_some() {
        activity::record(
            &state.db,
            &user,
            CATEGORY,
            "edited status page",
            Some(id.to_string()),
            &page.name,
            details,
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Removes the page with its subscribers. The services, incidents and
/// maintenance stay.
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require("status_pages.delete")?;
    let scope = find(&state.db, id).await?;
    let page = scope.page().ok_or(ApiError::NotFound)?;
    let before = activity::snapshot(&state.db, "status_pages", &id.to_string()).await;
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM status_pages WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let assets: Vec<String> = BRAND_ASSETS.iter().map(|name| page.asset(name)).collect();
    sqlx::query("DELETE FROM brand_assets WHERE name = ANY($1)")
        .bind(&assets)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::status_pages::forget();
    activity::record(
        &state.db,
        &user,
        CATEGORY,
        "deleted status page",
        None,
        &page.name,
        activity::deleted(before),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn upload_asset(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, name)): Path<(i64, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    user.require("status_pages.edit")?;
    if !BRAND_ASSETS.contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let scope = find(&state.db, id).await?;
    let page = scope.page().ok_or(ApiError::NotFound)?;
    let details = save_asset(&state.db, &page.asset(&name), &headers, &body).await?;
    activity::record(
        &state.db,
        &user,
        CATEGORY,
        &format!("uploaded a new {name} for"),
        Some(id.to_string()),
        &page.name,
        Some(details),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_asset(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, name)): Path<(i64, String)>,
) -> Result<StatusCode, ApiError> {
    user.require("status_pages.edit")?;
    if !BRAND_ASSETS.contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let scope = find(&state.db, id).await?;
    let page = scope.page().ok_or(ApiError::NotFound)?;
    let deleted = sqlx::query("DELETE FROM brand_assets WHERE name = $1")
        .bind(page.asset(&name))
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted > 0 {
        activity::record(
            &state.db,
            &user,
            CATEGORY,
            &format!("removed the {name} of"),
            Some(id.to_string()),
            &page.name,
            None,
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_come_from_the_name() {
        assert_eq!(slug_from("My Shop & Co."), "my-shop-co");
        assert_eq!(slug_from("  --  "), "");
        assert_eq!(slug_from(&"a".repeat(80)).len(), MAX_SLUG);
    }

    #[test]
    fn domains_are_hostnames() {
        let ok = |text: &str| clean_domain(text).unwrap();
        assert_eq!(ok(" "), None);
        assert_eq!(
            ok("https://Status.Shop.com/"),
            Some("status.shop.com".into())
        );
        for bad in [
            "shop",
            "status.shop.com:8080",
            "status.shop.com/path",
            "a b.com",
            "-a.com",
            "a..com",
        ] {
            assert!(clean_domain(bad).is_err(), "{bad}");
        }
    }
}
