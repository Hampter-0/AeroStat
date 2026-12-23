//! Extra status pages next to the main one. Every public answer is limited
//! to one page: the frontend works out which page a visitor is on and sends
//! its slug along, and `Scope` turns that into the services, incidents and
//! maintenance the visitor may see.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::extract::{FromRequestParts, Query, State};
use axum::http::request::Parts;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::error::ApiError;
use crate::site_settings;
use crate::state::AppState;

/// The slug of the page, set by the frontend server. Missing for the main page.
pub const PAGE_HEADER: &str = "x-aerostatus-page";

#[derive(Clone, sqlx::FromRow)]
pub struct StatusPage {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub domain: Option<String>,
    pub description: Option<String>,
    pub contact_url: Option<String>,
    pub theme: Option<String>,
    pub primary_color: Option<String>,
    pub hidden_notices: String,
    pub subscribe_email: bool,
    pub private: bool,
    pub password_hash: Option<String>,
    pub page_key: Option<String>,
}

impl StatusPage {
    pub fn is_private(&self) -> bool {
        self.private && self.password_hash.is_some()
    }

    /// The name of its logo or favicon in brand_assets.
    pub fn asset(&self, name: &str) -> String {
        format!("page-{}-{name}", self.id)
    }

    /// The address visitors use: its own domain, or a path on the main
    /// address. None while the main address is not set.
    fn address(&self, main: Option<&str>) -> Option<String> {
        if let Some(domain) = &self.domain {
            let scheme = match main {
                Some(url) if url.starts_with("http://") => "http",
                _ => "https",
            };
            return Some(format!("{scheme}://{domain}"));
        }
        main.map(|url| format!("{}/s/{}", url.trim_end_matches('/'), self.slug))
    }
}

struct Pages {
    list: Vec<Arc<StatusPage>>,
    /// The services on each page, with the main page under None.
    services: HashMap<Option<i64>, Arc<HashSet<String>>>,
}

struct Cached {
    loaded: Instant,
    pages: Arc<Pages>,
}

/// Every visit needs the pages, so they are kept in memory for a moment, like
/// the settings. `forget` runs after each change in the panel.
static CACHE: RwLock<Option<Cached>> = RwLock::new(None);
const CACHE_FOR: Duration = Duration::from_secs(5);

pub fn forget() {
    if let Ok(mut cache) = CACHE.write() {
        *cache = None;
    }
}

async fn load(db: &PgPool) -> anyhow::Result<Arc<Pages>> {
    if let Ok(cache) = CACHE.read() {
        if let Some(cached) = cache.as_ref() {
            if cached.loaded.elapsed() < CACHE_FOR {
                return Ok(cached.pages.clone());
            }
        }
    }
    let list: Vec<StatusPage> = sqlx::query_as(
        r#"
        SELECT id, name, slug, domain, description, contact_url, theme, primary_color,
            hidden_notices, subscribe_email, private, password_hash, page_key
        FROM status_pages ORDER BY name, id
        "#,
    )
    .fetch_all(db)
    .await?;
    let rows: Vec<(Option<i64>, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT page_id, service_id FROM status_page_services UNION ALL SELECT NULL, s.id FROM services s WHERE {}",
        crate::subscribers::ON_PAGE
    )))
    .fetch_all(db)
    .await?;
    let mut services: HashMap<Option<i64>, HashSet<String>> = HashMap::new();
    for (page, service) in rows {
        services.entry(page).or_default().insert(service);
    }
    let pages = Arc::new(Pages {
        list: list.into_iter().map(Arc::new).collect(),
        services: services
            .into_iter()
            .map(|(page, ids)| (page, Arc::new(ids)))
            .collect(),
    });
    if let Ok(mut cache) = CACHE.write() {
        *cache = Some(Cached {
            loaded: Instant::now(),
            pages: pages.clone(),
        });
    }
    Ok(pages)
}

/// The extra pages a service is on.
pub async fn pages_with(db: &PgPool, service_id: &str) -> Vec<i64> {
    let Ok(pages) = load(db).await else {
        return Vec::new();
    };
    pages
        .services
        .iter()
        .filter(|(_, ids)| ids.contains(service_id))
        .filter_map(|(page, _)| *page)
        .collect()
}

/// What an answer may show.
#[derive(Clone)]
pub enum Scope {
    /// Everything, for the panel.
    Everything,
    Main,
    Page(Arc<StatusPage>),
}

impl FromRequestParts<AppState> for Scope {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(value) = parts.headers.get(PAGE_HEADER) else {
            return Ok(Scope::Main);
        };
        let slug = value.to_str().map_err(|_| ApiError::NotFound)?;
        let pages = load(&state.db).await?;
        pages
            .list
            .iter()
            .find(|page| page.slug == slug)
            .map(|page| Scope::Page(page.clone()))
            .ok_or(ApiError::NotFound)
    }
}

impl Scope {
    /// The main page and every extra one.
    pub async fn all(db: &PgPool) -> anyhow::Result<Vec<Scope>> {
        let mut scopes = vec![Scope::Main];
        for page in &load(db).await?.list {
            scopes.push(Scope::Page(page.clone()));
        }
        Ok(scopes)
    }

    pub fn page(&self) -> Option<&StatusPage> {
        match self {
            Scope::Page(page) => Some(page),
            _ => None,
        }
    }

    pub fn page_id(&self) -> Option<i64> {
        self.page().map(|page| page.id)
    }

    /// Keeps cached answers of one page away from the others.
    pub fn cache_key(&self) -> String {
        match self {
            Scope::Everything => "everything".to_string(),
            Scope::Main => "main".to_string(),
            Scope::Page(page) => format!("page-{}", page.id),
        }
    }

    /// SQL that is true when the service aliased `s` is on this page.
    pub fn service_sql(&self) -> String {
        match self {
            Scope::Everything => "TRUE".to_string(),
            Scope::Main => crate::subscribers::ON_PAGE.to_string(),
            Scope::Page(page) => format!(
                "EXISTS (SELECT 1 FROM status_page_services on_this WHERE on_this.page_id = {} AND on_this.service_id = s.id)",
                page.id
            ),
        }
    }

    /// SQL that is true when an incident or maintenance shows on this page:
    /// one of its services does. Without services it is about the main page.
    /// `table` is incidents or maintenance.
    pub fn event_sql(&self, table: &str) -> String {
        match self {
            Scope::Everything => "TRUE".to_string(),
            Scope::Main => format!(
                "((COALESCE(cardinality({table}.affected_services), 0) = 0 AND NOT {table}.off_main_page) \
                 OR EXISTS (SELECT 1 FROM services s WHERE s.id = ANY({table}.affected_services) AND {}))",
                self.service_sql()
            ),
            Scope::Page(page) => format!(
                "EXISTS (SELECT 1 FROM status_page_services on_this WHERE on_this.page_id = {} AND on_this.service_id = ANY({table}.affected_services))",
                page.id
            ),
        }
    }

    /// The services on this page, or None when there is no limit.
    pub async fn services(&self, db: &PgPool) -> anyhow::Result<Option<Arc<HashSet<String>>>> {
        if matches!(self, Scope::Everything) {
            return Ok(None);
        }
        let pages = load(db).await?;
        Ok(Some(
            pages
                .services
                .get(&self.page_id())
                .cloned()
                .unwrap_or_default(),
        ))
    }

    /// A 404 for a service that is not on this page, the same as for one that
    /// does not exist.
    pub async fn require_service(&self, db: &PgPool, id: &str) -> Result<(), ApiError> {
        match self.services(db).await? {
            Some(ids) if !ids.contains(id) => Err(ApiError::NotFound),
            _ => Ok(()),
        }
    }

    /// Leaves only the services of this page in a list.
    pub async fn keep(&self, db: &PgPool, ids: &[String]) -> anyhow::Result<Vec<String>> {
        Ok(match self.services(db).await? {
            None => ids.to_vec(),
            Some(on_page) => ids
                .iter()
                .filter(|id| on_page.contains(*id))
                .cloned()
                .collect(),
        })
    }

    /// The name visitors see at the top of the page.
    pub async fn site_name(&self, db: &PgPool) -> String {
        match self {
            Scope::Page(page) => page.name.clone(),
            _ => site_settings::site_name(db).await,
        }
    }

    /// The address of the page without a trailing slash, when it is known.
    pub async fn address(&self, db: &PgPool) -> Option<String> {
        let main = site_settings::public_url(db).await;
        match self {
            Scope::Page(page) => page.address(main.as_deref()),
            _ => main.map(|url| url.trim_end_matches('/').to_string()),
        }
    }
}

#[derive(Deserialize)]
pub struct LookupQuery {
    #[serde(default)]
    host: String,
    #[serde(default)]
    slug: String,
}

#[derive(Serialize)]
pub struct Lookup {
    /// The slug of the page, or None for the main page.
    page: Option<String>,
    id: Option<i64>,
    /// The page was found by its own domain.
    own_domain: bool,
    private: bool,
}

/// `GET /api/page-lookup`: which page an address belongs to, for the
/// frontend server. A domain always wins, so the address of one page never
/// opens another. An unknown slug is a 404, an unknown domain the main page.
pub async fn lookup(
    State(state): State<AppState>,
    Query(query): Query<LookupQuery>,
) -> Result<Json<Lookup>, ApiError> {
    let pages = load(&state.db).await?;
    let host = query.host.to_lowercase();
    let by_domain = pages
        .list
        .iter()
        .find(|page| page.domain.as_deref() == Some(host.as_str()));
    let found = match by_domain {
        Some(page) => Some(page),
        None if query.slug.is_empty() => None,
        None => Some(
            pages
                .list
                .iter()
                .find(|page| page.slug == query.slug)
                .ok_or(ApiError::NotFound)?,
        ),
    };
    Ok(Json(match found {
        Some(page) => Lookup {
            page: Some(page.slug.clone()),
            id: Some(page.id),
            own_domain: by_domain.is_some(),
            private: page.is_private(),
        },
        None => Lookup {
            page: None,
            id: None,
            own_domain: false,
            private: crate::page_access::is_private(&state.db, &Scope::Main).await,
        },
    }))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn page(id: i64, slug: &str, domain: Option<&str>) -> StatusPage {
        StatusPage {
            id,
            name: slug.to_string(),
            slug: slug.to_string(),
            domain: domain.map(str::to_string),
            description: None,
            contact_url: None,
            theme: None,
            primary_color: None,
            hidden_notices: String::new(),
            subscribe_email: false,
            private: false,
            password_hash: None,
            page_key: None,
        }
    }

    #[test]
    fn address_uses_the_domain_or_the_main_address() {
        let main = Some("https://status.example.com/");
        assert_eq!(
            page(1, "shop", None).address(main).as_deref(),
            Some("https://status.example.com/s/shop")
        );
        assert_eq!(page(1, "shop", None).address(None), None);
        let own = page(1, "shop", Some("status.shop.test"));
        assert_eq!(
            own.address(main).as_deref(),
            Some("https://status.shop.test")
        );
        assert_eq!(
            own.address(None).as_deref(),
            Some("https://status.shop.test")
        );
    }

    #[test]
    fn every_page_has_its_own_filter_and_cache() {
        let one = Scope::Page(Arc::new(page(1, "one", None)));
        let two = Scope::Page(Arc::new(page(2, "two", None)));
        let keys = [
            one.cache_key(),
            two.cache_key(),
            Scope::Main.cache_key(),
            Scope::Everything.cache_key(),
        ];
        let unique: HashSet<&String> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len());
        assert!(one.service_sql().contains("page_id = 1 "));
        assert!(two.event_sql("incidents").contains("page_id = 2 "));
        assert_eq!(Scope::Everything.event_sql("incidents"), "TRUE");
        assert_ne!(Scope::Main.service_sql(), "TRUE");
    }

    #[test]
    fn private_needs_a_password() {
        let mut page = page(1, "one", None);
        page.private = true;
        assert!(!page.is_private());
        page.password_hash = Some("hash".into());
        assert!(page.is_private());
    }
}
