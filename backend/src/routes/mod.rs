mod cards;
mod incidents;
mod maintenance;
pub mod manage;
mod metrics;
mod push;
mod response_times;
pub mod settings;
pub mod status;
mod subscribe;
mod uptime;

use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub async fn root() -> &'static str {
    "Statuspage API is running"
}

pub async fn health() -> &'static str {
    "ok"
}

pub fn build(state: AppState) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/api/status", get(status::get))
        .route("/api/live", get(crate::live::public))
        .route("/api/calendar/{token}", get(maintenance::calendar))
        .route("/api/metrics", get(metrics::get))
        .route("/api/push/{token}", get(push::receive).post(push::receive))
        .route(
            "/api/subscribe",
            get(subscribe::options).post(subscribe::subscribe),
        )
        .route("/api/subscribe/confirm", post(subscribe::confirm))
        .route(
            "/api/unsubscribe/{token}",
            get(subscribe::lookup).post(subscribe::unsubscribe),
        )
        .route("/api/cards/{id}", get(cards::get))
        .route("/api/incidents", get(incidents::list))
        .route("/api/incidents/{id}", get(incidents::get))
        .route("/api/maintenance", get(maintenance::list))
        .route("/api/maintenance/{id}", get(maintenance::get))
        .route("/api/uptime", get(uptime::summary))
        .route("/api/uptime/{service_id}", get(uptime::get))
        .route("/api/uptime/{service_id}/history", get(uptime::history))
        .route("/api/uptime/{service_id}/badge", get(uptime::badge_data))
        .route("/api/response-times", get(response_times::get))
        .route("/api/settings", get(settings::get))
        .route("/api/page-lookup", get(crate::status_pages::lookup))
        .route("/api/page-access", post(crate::page_access::unlock))
        .route("/api/page-access/check", post(crate::page_access::check))
        .route("/api/trusted-proxies", get(settings::trusted_proxies))
        .route("/api/brand/email-logo", get(settings::email_logo))
        .route("/api/brand/{name}", get(settings::brand_asset))
        .nest("/api/manage", manage::router())
        .with_state(state)
}
