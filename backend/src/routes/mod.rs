mod cards;
mod incidents;
mod maintenance;
pub mod manage;
mod push;
mod response_times;
pub mod settings;
mod status;
mod uptime;

use axum::{routing::get, Router};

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
        .route("/api/push/{token}", get(push::receive).post(push::receive))
        .route("/api/cards/{id}", get(cards::get))
        .route("/api/incidents", get(incidents::list))
        .route("/api/incidents/{id}", get(incidents::get))
        .route("/api/maintenance", get(maintenance::list))
        .route("/api/maintenance/{id}", get(maintenance::get))
        .route("/api/uptime/{service_id}", get(uptime::get))
        .route("/api/uptime/{service_id}/history", get(uptime::history))
        .route("/api/response-times", get(response_times::get))
        .route("/api/settings", get(settings::get))
        .route("/api/trusted-proxies", get(settings::trusted_proxies))
        .route("/api/brand/email-logo", get(settings::email_logo))
        .route("/api/brand/{name}", get(settings::brand_asset))
        .nest("/api/manage", manage::router())
        .with_state(state)
}
