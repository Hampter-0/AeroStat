mod activity;
mod api_keys;
mod backups;
mod checks;
pub mod code_themes;
mod dashboard;
mod deliveries;
mod docker;
mod email;
mod help;
mod incidents;
mod invites;
mod maintenance;
mod notifications;
mod passkeys;
mod password_reset;
mod profile;
mod roles;
mod server_figures;
mod service_tools;
mod services;
mod session;
mod sessions;
mod settings;
pub mod setup;
mod status_pages;
mod subscribers;
mod system;
mod templates;
mod timeline;
mod two_factor;
mod users;
mod version;

use axum::routing::{delete, get, patch, post, put};
use axum::Router;

use crate::state::AppState;

pub use users::{create_admin_from_cli, reset_password_from_cli};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/live", get(crate::live::panel))
        .route("/setup", get(setup::status).post(setup::create_owner))
        .route("/setup/check", post(setup::check))
        .route("/login", post(session::login))
        .route("/login/options", get(passkeys::login_options))
        .route("/login/two-factor", post(two_factor::verify_login))
        .route("/login/two-factor/email", post(two_factor::send_login_code))
        .route("/login/passkey", post(passkeys::start_login))
        .route("/password-reset", post(password_reset::request))
        .route("/password-reset/check", get(password_reset::check))
        .route("/password-reset/confirm", post(password_reset::confirm))
        .route("/invites/check", get(invites::check))
        .route("/invites/accept", post(invites::accept))
        .route("/login/passkey/finish", post(passkeys::finish_login))
        .route("/logout", post(session::logout))
        .route("/me", get(session::me))
        .route("/version", get(version::get))
        .route("/help/status", get(help::status))
        .route("/backups", get(backups::list).post(backups::create))
        .route(
            "/backups/upload",
            post(backups::upload).layer(axum::extract::DefaultBodyLimit::max(
                crate::backups::MAX_UPLOAD_BYTES as usize,
            )),
        )
        .route("/backups/failure", delete(backups::dismiss_failure))
        .route("/backups/{id}", delete(backups::delete))
        .route("/backups/{id}/download", get(backups::download))
        .route("/backups/{id}/restore", post(backups::restore))
        .route("/version/check", post(version::check))
        .route("/system", get(system::get))
        .route(
            "/system/update",
            get(system::update_state).post(system::start_update),
        )
        .route(
            "/status-pages",
            get(status_pages::list).post(status_pages::create),
        )
        .route(
            "/status-pages/{id}",
            get(status_pages::get)
                .patch(status_pages::update)
                .delete(status_pages::delete),
        )
        .route(
            "/status-pages/{id}/brand/{name}",
            put(status_pages::upload_asset).delete(status_pages::delete_asset),
        )
        .route("/subscribers", get(subscribers::list))
        .route("/subscribers/settings", put(subscribers::save_settings))
        .route("/subscribers/events", put(subscribers::save_events))
        .route("/subscribers/{id}", delete(subscribers::delete))
        .route("/deliveries", get(deliveries::list))
        .route("/checks", get(checks::list))
        .route("/status", get(crate::routes::status::get_all))
        .route("/deliveries/{id}", get(deliveries::get))
        .route("/deliveries/{id}/retry", post(deliveries::retry))
        .route("/profile", patch(profile::update))
        .route("/profile/password", post(profile::change_password))
        .route("/profile/sessions", get(sessions::list))
        .route(
            "/profile/passkeys",
            get(passkeys::list).post(passkeys::start_registration),
        )
        .route(
            "/profile/passkeys/finish",
            post(passkeys::finish_registration),
        )
        .route("/profile/passkeys/{id}", delete(passkeys::delete))
        .route("/profile/password-login", put(passkeys::set_password_login))
        .route("/profile/two-factor", get(two_factor::status))
        .route("/profile/two-factor/app", post(two_factor::start_app))
        .route(
            "/profile/two-factor/app/confirm",
            post(two_factor::confirm_app),
        )
        .route(
            "/profile/two-factor/app/disable",
            post(two_factor::disable_app),
        )
        .route("/profile/two-factor/email", post(two_factor::start_email))
        .route(
            "/profile/two-factor/email/confirm",
            post(two_factor::confirm_email),
        )
        .route(
            "/profile/two-factor/email/disable/code",
            post(two_factor::start_disable_email),
        )
        .route(
            "/profile/two-factor/email/disable",
            post(two_factor::disable_email),
        )
        .route(
            "/profile/two-factor/recovery",
            post(two_factor::new_recovery_codes),
        )
        .route(
            "/profile/two-factor/preferred",
            put(two_factor::set_preferred),
        )
        .route("/profile/sessions/others", delete(sessions::end_others))
        .route("/profile/sessions/{id}", delete(sessions::end))
        .route(
            "/profile/notifications",
            get(email::my_notifications).put(email::update_my_notifications),
        )
        .route(
            "/profile/avatar",
            put(profile::upload_avatar).delete(profile::delete_avatar),
        )
        .route("/avatar/{id}", get(profile::avatar))
        .route("/dashboard", get(dashboard::get))
        .route("/activity", get(activity::list))
        .route("/users", get(users::list).post(users::create))
        .route("/users/invites", get(invites::list).post(invites::create))
        .route("/users/invites/{id}", delete(invites::delete))
        .route("/roles", get(roles::list).post(roles::create))
        .route(
            "/roles/{id}",
            get(roles::get).patch(roles::update).delete(roles::delete),
        )
        .route("/users/{id}", patch(users::update).delete(users::delete))
        .route("/users/{id}/view-as", post(users::view_as))
        .route("/view-as/stop", post(users::stop_view_as))
        .route(
            "/users/{id}/reset-two-factor",
            post(users::reset_two_factor),
        )
        .route(
            "/incidents",
            get(crate::routes::incidents::list_all).post(incidents::create),
        )
        .route(
            "/incidents/{id}",
            get(crate::routes::incidents::get_any)
                .patch(incidents::update)
                .delete(incidents::delete),
        )
        .route("/incidents/{id}/updates", post(incidents::add_update))
        .route(
            "/incidents/{id}/meeting",
            get(incidents::meeting).put(incidents::set_meeting),
        )
        .route(
            "/incidents/{id}/updates/{update_id}",
            patch(incidents::edit_update).delete(incidents::delete_update),
        )
        .route("/services", get(services::list).post(services::create))
        .route("/services/check-now", post(services::check_now))
        .route("/services/order", put(service_tools::order))
        .route("/services/bulk", post(service_tools::bulk))
        .route("/services/{id}/clone", post(service_tools::clone))
        .route(
            "/services/{id}/history",
            delete(service_tools::clear_history),
        )
        .route("/services/{id}/overview", get(service_tools::overview))
        .route(
            "/services/{id}/response-times",
            get(service_tools::response_times),
        )
        .route("/services/{id}/server", get(server_figures::get))
        .route("/response-times", get(service_tools::many_response_times))
        .route("/services/{id}/uptime", get(crate::routes::uptime::get_any))
        .route("/services/{id}/test", post(services::test_now))
        .route(
            "/services/{id}",
            patch(services::update).delete(services::delete),
        )
        .route("/services/{id}/pause", post(services::pause))
        .route("/settings", get(settings::get).patch(settings::update))
        .route(
            "/settings/private-page",
            get(crate::page_access::overview).put(crate::page_access::update),
        )
        .route(
            "/notifications",
            get(notifications::get).put(notifications::update),
        )
        .route("/notifications/test", post(notifications::test))
        .route(
            "/notifications/calendar",
            post(notifications::new_calendar).delete(notifications::remove_calendar),
        )
        .route(
            "/notifications/calendar/options",
            put(notifications::calendar_options),
        )
        .route(
            "/notifications/channels/{channel}",
            put(notifications::set_channel),
        )
        .route("/api-keys", get(api_keys::list).post(api_keys::create))
        .route("/api-keys/{id}", delete(api_keys::delete))
        .route(
            "/notifications/push/{kind}",
            put(notifications::save_push).delete(notifications::remove_push),
        )
        .route(
            "/notifications/push/{kind}/test",
            post(notifications::test_push),
        )
        .route(
            "/notifications/templates",
            get(templates::list).put(templates::save),
        )
        .route("/notifications/templates/preview", post(templates::preview))
        .route("/notifications/templates/test", post(templates::test))
        .route(
            "/code-themes",
            get(code_themes::list).post(code_themes::create),
        )
        .route("/code-themes/import", post(code_themes::import))
        .route(
            "/code-themes/{id}",
            put(code_themes::update).delete(code_themes::delete),
        )
        .route("/code-themes/{id}/enabled", put(code_themes::set_enabled))
        .route("/code-themes/{id}/export", get(code_themes::export))
        .route("/email", get(email::get))
        .route("/email/test", post(email::test))
        .route("/email/settings", put(email::save_settings))
        .route("/email/layout", get(email::layout).put(email::save_layout))
        .route("/email/layout/preview", post(email::preview_layout))
        .route(
            "/brand/{name}",
            put(settings::upload_asset).delete(settings::delete_asset),
        )
        .route("/docker-hosts", get(docker::list).post(docker::create))
        .route(
            "/docker-hosts/{id}",
            patch(docker::update).delete(docker::delete),
        )
        .route("/docker/containers", get(docker::containers))
        .route("/groups", post(services::create_group))
        .route(
            "/groups/{id}",
            patch(services::update_group).delete(services::delete_group),
        )
        .route("/groups/order", put(service_tools::group_order))
        .route(
            "/maintenance",
            get(crate::routes::maintenance::list_all).post(maintenance::create),
        )
        .route(
            "/maintenance/{id}",
            get(crate::routes::maintenance::get_any)
                .patch(maintenance::update)
                .delete(maintenance::delete),
        )
        .route("/maintenance/{id}/cancel", post(maintenance::cancel))
        .route(
            "/maintenance/{id}/reactivate",
            post(maintenance::reactivate),
        )
        .route("/maintenance/{id}/updates", post(maintenance::add_update))
        .route(
            "/maintenance/{id}/updates/{update_id}",
            patch(maintenance::edit_update).delete(maintenance::delete_update),
        )
        .layer(axum::middleware::from_fn(crate::live::after_change))
}
