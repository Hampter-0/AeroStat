use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct Permission {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    /// Needed before this one makes sense, like viewing before editing.
    pub parent: Option<&'static str>,
}

#[derive(Serialize)]
pub struct PermissionGroup {
    pub key: &'static str,
    pub label: &'static str,
    pub permissions: &'static [Permission],
}

const fn perm(
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    parent: Option<&'static str>,
) -> Permission {
    Permission {
        key,
        label,
        hint,
        parent,
    }
}

/// Every permission a role can hold, grouped the way the panel shows them.
pub static PERMISSION_GROUPS: &[PermissionGroup] = &[
    PermissionGroup {
        key: "incidents",
        label: "Incidents",
        permissions: &[
            perm("incidents.view", "View incidents", "Open incidents in the panel.", None),
            perm("incidents.create", "Create incidents", "Post a new incident.", Some("incidents.view")),
            perm("incidents.update", "Post updates", "Add updates to an incident's timeline.", Some("incidents.view")),
            perm("incidents.edit", "Edit incidents", "Change the details and edit or remove timeline updates.", Some("incidents.view")),
            perm("incidents.delete", "Delete incidents", "Remove an incident for good.", Some("incidents.view")),
        ],
    },
    PermissionGroup {
        key: "maintenance",
        label: "Maintenance",
        permissions: &[
            perm("maintenance.view", "View maintenance", "Open maintenance in the panel.", None),
            perm("maintenance.create", "Schedule maintenance", "Plan a new maintenance window.", Some("maintenance.view")),
            perm("maintenance.update", "Post updates", "Add updates to a maintenance timeline.", Some("maintenance.view")),
            perm("maintenance.edit", "Edit maintenance", "Change the details and edit or remove timeline updates.", Some("maintenance.view")),
            perm("maintenance.cancel", "Cancel and reactivate", "Cancel planned maintenance or bring it back.", Some("maintenance.view")),
            perm("maintenance.delete", "Delete maintenance", "Remove maintenance for good.", Some("maintenance.view")),
        ],
    },
    PermissionGroup {
        key: "services",
        label: "Services",
        permissions: &[
            perm("services.view", "View services", "See the services and their checks in the panel.", None),
            perm("services.create", "Add services", "Add a new service to check.", Some("services.view")),
            perm("services.edit", "Edit services", "Change a service and its place in the list.", Some("services.view")),
            perm("services.delete", "Delete services", "Remove a service and its check history.", Some("services.view")),
            perm("services.check", "Check now", "Run all checks, or one, right away.", Some("services.view")),
        ],
    },
    PermissionGroup {
        key: "groups",
        label: "Service groups",
        permissions: &[
            perm("groups.create", "Add groups", "Add a new group of services.", Some("services.view")),
            perm("groups.edit", "Edit groups", "Rename groups and change their order.", Some("services.view")),
            perm("groups.delete", "Delete groups", "Remove a group; its services move to Other.", Some("services.view")),
        ],
    },
    PermissionGroup {
        key: "status_pages",
        label: "Status pages",
        permissions: &[
            perm("status_pages.view", "View status pages", "See the extra status pages and what is on them.", None),
            perm("status_pages.create", "Add status pages", "Make a new status page.", Some("status_pages.view")),
            perm("status_pages.edit", "Edit status pages", "Change a page's services, look, address and password.", Some("status_pages.view")),
            perm("status_pages.delete", "Delete status pages", "Remove a page and its subscribers.", Some("status_pages.view")),
        ],
    },
    PermissionGroup {
        key: "subscribers",
        label: "Subscribers",
        permissions: &[
            perm("subscribers.view", "View subscribers", "See who gets updates by email, with their email addresses.", None),
            perm("subscribers.edit", "Turn subscribing on or off", "Let visitors subscribe to updates by email on the status page.", Some("subscribers.view")),
            perm("subscribers.delete", "Remove subscribers", "Stop sending updates to an address.", Some("subscribers.view")),
        ],
    },
    PermissionGroup {
        key: "settings",
        label: "Settings",
        permissions: &[
            perm("settings.general", "General", "Site name, description and contact link.", None),
            perm("settings.appearance", "Appearance", "Logo, favicon and accent colour.", None),
            perm("settings.monitoring", "Monitoring", "Check history, when a service is down and slow warnings.", None),
            perm("settings.docker", "Docker hosts", "The Docker servers that container checks use.", None),
            perm("settings.time", "Time & region", "The time zone the status page uses.", None),
            perm(
                "settings.code",
                "Custom code",
                "Your own CSS, HTML and JavaScript on the public status page. JavaScript runs for every visitor, so only give this to people you trust completely.",
                None,
            ),
            perm("settings.notifications", "Notifications", "Discord, Slack, Telegram and the other channels, which events they get and the message templates.", None),
        ],
    },
    PermissionGroup {
        key: "activity",
        label: "Activity",
        permissions: &[perm(
            "activity.view",
            "View activity",
            "The activity log and recent activity on the dashboard, for the parts this role can see.",
            None,
        )],
    },
    PermissionGroup {
        key: "system",
        label: "System",
        permissions: &[
            perm("system.view", "View system", "Server info, version, updates and health.", None),
            perm("system.email", "Email settings", "See the mail server settings and send a test email.", Some("system.view")),
            perm(
                "system.backups",
                "Backups",
                "Make, download and delete backups and set the schedule. A backup holds everything, password hashes included.",
                Some("system.view"),
            ),
            perm(
                "system.deliveries",
                "Delivery log",
                "See every message sent to the notification channels and by email, with the email addresses.",
                Some("system.view"),
            ),
            perm(
                "system.deliveries_retry",
                "Send again",
                "Send a failed message again from the delivery log.",
                Some("system.deliveries"),
            ),
            perm(
                "system.api_keys",
                "API keys",
                "Make and revoke keys for /metrics. A key can read the state of every service.",
                Some("system.view"),
            ),
        ],
    },
    PermissionGroup {
        key: "users",
        label: "Users",
        permissions: &[
            perm("users.view", "View users", "See who can sign in, their roles and their sign-ins in the activity log.", None),
            perm("users.create", "Create users", "Add a new account.", Some("users.view")),
            perm("users.edit", "Edit users", "Change email, password, roles and extra permissions.", Some("users.view")),
            perm("users.delete", "Delete users", "Remove an account.", Some("users.view")),
        ],
    },
    PermissionGroup {
        key: "roles",
        label: "Roles",
        permissions: &[
            perm("roles.view", "View roles", "See the roles and what they allow.", None),
            perm("roles.create", "Create roles", "Add a new role.", Some("roles.view")),
            perm("roles.edit", "Edit roles", "Change a role's name and permissions.", Some("roles.view")),
            perm("roles.delete", "Delete roles", "Remove a role from everyone who has it.", Some("roles.view")),
        ],
    },
];

fn find_permission(key: &str) -> Option<&'static Permission> {
    PERMISSION_GROUPS
        .iter()
        .flat_map(|group| group.permissions.iter())
        .find(|permission| permission.key == key)
}

/// Checks every key and adds the permissions they depend on, sorted and
/// without duplicates.
pub fn normalize_permissions(permissions: &[String]) -> Result<Vec<String>, ApiError> {
    let mut result: Vec<String> = Vec::new();
    for key in permissions {
        let first = find_permission(key)
            .ok_or_else(|| ApiError::BadRequest(format!("Unknown permission: {key}")))?;
        let mut current = Some(first);
        while let Some(permission) = current {
            if !result.iter().any(|existing| existing == permission.key) {
                result.push(permission.key.to_string());
            }
            current = permission.parent.and_then(find_permission);
        }
    }
    result.sort();
    Ok(result)
}

/// Checked against when a login matches no account, so an unknown username
/// takes as long to refuse as a wrong password.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    Argon2::default()
        .hash_password(b"not-a-real-password")
        .map(|hash: PasswordHash| hash.to_string())
        .unwrap_or_default()
});

pub fn dummy_hash() -> String {
    DUMMY_HASH.clone()
}

pub async fn hash_password(password: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash: PasswordHash| hash.to_string())
            .map_err(|e| anyhow::anyhow!("hashing failed: {e}"))
    })
    .await?
}

/// Saves a new password and logs the user out everywhere, except in the
/// session with this token hash.
pub async fn set_password(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: i64,
    hash: &str,
    keep_session: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(hash)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash IS DISTINCT FROM $2")
        .bind(user_id)
        .bind(keep_session)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn verify_password(password: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .verify_password(password.as_bytes(), hash.as_str())
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

/// Returns (token for the client, hash to store). Only the hash ever hits the database.
pub fn new_session_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes[..]);
    let token = hex::encode(bytes);
    let hash = hash_token(&token);
    (token, hash)
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct CurrentUser {
    pub id: i64,
    pub username: String,
    pub email: Option<String>,
    /// True when the user is an admin.
    pub is_admin: bool,
    /// Everything the user's roles and extra permissions allow together.
    pub permissions: Vec<String>,
    pub roles: Vec<String>,
    /// "Admin" when the user is an admin, for the label in the panel.
    pub super_roles: Vec<String>,
    /// Permissions given to the user directly, next to their roles.
    pub extra_permissions: Vec<String>,
    pub avatar_version: Option<i64>,
    /// An admin requires two-factor and the user hasn't set any up yet. Until
    /// then only the profile works.
    pub two_factor_setup_required: bool,
    /// Made with create-admin on the server. Only the owner can change other
    /// admins, and nobody but the owner can change the owner's account.
    pub owner: bool,
    /// The address this request came from, for the activity log. Empty when
    /// the user was loaded outside a request.
    #[sqlx(skip)]
    #[serde(skip)]
    pub ip: Option<String>,
    /// The admin viewing the panel as this user, when that is what this
    /// session is for.
    #[sqlx(skip)]
    pub impersonated_by: Option<Impersonator>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Impersonator {
    pub id: i64,
    pub username: String,
}

/// Columns for loading a CurrentUser from the users table aliased as `u`.
pub const CURRENT_USER_COLUMNS: &str = "u.id, u.username, u.email, u.owner, \
     user_is_super(u.id) AS is_admin, user_permissions(u.id) AS permissions, \
     (CASE WHEN u.super_user THEN ARRAY['Admin'] ELSE ARRAY[]::text[] END || ARRAY(SELECT r.name FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id ORDER BY r.name)) AS roles, \
     (CASE WHEN u.super_user THEN ARRAY['Admin'] ELSE ARRAY[]::text[] END) AS super_roles, \
     u.permissions AS extra_permissions, \
     EXTRACT(EPOCH FROM u.avatar_updated_at)::bigint AS avatar_version, \
     (u.two_factor_required AND u.totp_secret IS NULL AND NOT u.email_two_factor \
      AND NOT (NOT u.password_login AND EXISTS (SELECT 1 FROM passkeys p WHERE p.user_id = u.id))) \
      AS two_factor_setup_required";

pub async fn load_user(db: &sqlx::PgPool, id: i64) -> Result<CurrentUser, ApiError> {
    let query = format!("SELECT {CURRENT_USER_COLUMNS} FROM users u WHERE u.id = $1");
    let user: Option<CurrentUser> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(db)
        .await?;
    user.ok_or(ApiError::NotFound)
}

impl CurrentUser {
    pub fn require(&self, permission: &str) -> Result<(), ApiError> {
        if self.is_admin || self.permissions.iter().any(|p| p == permission) {
            return Ok(());
        }
        Err(ApiError::Forbidden)
    }

    pub fn has(&self, permission: &str) -> bool {
        self.is_admin || self.permissions.iter().any(|p| p == permission)
    }

    /// Whether this user already holds everything a role grants, so handing it
    /// out can't give anyone more than this user has.
    pub fn covers(&self, super_user: bool, permissions: &[String]) -> bool {
        if self.is_admin {
            return true;
        }
        !super_user && permissions.iter().all(|permission| self.has(permission))
    }
}

pub fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let header = headers.get(axum::http::header::AUTHORIZATION)?;
    let value = header.to_str().ok()?;
    value
        .strip_prefix("Bearer ")
        .map(|token| token.trim().to_string())
}

/// A signed-in user with what the session row adds: who views the panel as
/// them, and whether the session was used in the last minute.
#[derive(sqlx::FromRow)]
struct SessionUser {
    #[sqlx(flatten)]
    user: CurrentUser,
    impersonator_id: Option<i64>,
    impersonator_name: Option<String>,
    recently_used: bool,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let token_hash = hash_token(&token);

        let query = format!(
            "SELECT {CURRENT_USER_COLUMNS}, i.id AS impersonator_id, i.username AS impersonator_name, \
             s.last_used_at > now() - interval '1 minute' AS recently_used \
             FROM sessions s JOIN users u ON u.id = s.user_id LEFT JOIN users i ON i.id = s.impersonator_id \
             WHERE s.token_hash = $1 AND s.expires_at > now() AND NOT u.suspended"
        );
        let row: Option<SessionUser> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(&token_hash)
            .fetch_optional(&state.db)
            .await?;
        let row = row.ok_or(ApiError::Unauthorized)?;
        let mut user = row.user;
        if user.two_factor_setup_required && !allowed_before_setup(parts.uri.path()) {
            return Err(ApiError::Forbidden);
        }
        if let (Some(id), Some(username)) = (row.impersonator_id, row.impersonator_name) {
            if parts.method != axum::http::Method::GET
                && !["/logout", "/view-as/stop"].contains(&parts.uri.path())
            {
                return Err(ApiError::BadRequest(
                    "Nothing can be changed while you view the panel as someone else.".into(),
                ));
            }
            user.impersonated_by = Some(Impersonator { id, username });
        }

        // At most once a minute, so browsing the panel doesn't write on every request.
        let ip = crate::login_guard::client_ip(&parts.headers);
        user.ip = known_ip(&ip);
        if row.recently_used {
            return Ok(user);
        }
        let touched = sqlx::query(
            r#"
            UPDATE sessions
            SET last_used_at = now(), ip = COALESCE($2, ip), user_agent = COALESCE($3, user_agent)
            WHERE token_hash = $1 AND last_used_at < now() - interval '1 minute'
            "#,
        )
        .bind(&token_hash)
        .bind(known_ip(&ip))
        .bind(user_agent(&parts.headers))
        .execute(&state.db)
        .await;
        if let Err(e) = touched {
            tracing::warn!("Could not update the session's last use: {e}");
        }

        Ok(user)
    }
}

/// What someone who still has to set up two-factor may use: their profile,
/// sign-out and the basics the panel layout needs.
fn allowed_before_setup(path: &str) -> bool {
    path == "/me"
        || path == "/logout"
        || path == "/version"
        || path.starts_with("/profile")
        || path.starts_with("/avatar")
}

/// None when the frontend didn't pass the visitor's IP on.
pub fn known_ip(ip: &str) -> Option<String> {
    if ip == "unknown" {
        None
    } else {
        Some(ip.chars().take(64).collect())
    }
}

pub fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(|agent| agent.chars().take(400).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with argon2 0.5. Passwords stored by older versions must keep
    // working after a library update.
    const STORED: &str = "$argon2id$v=19$m=19456,t=2,p=1$DdQl8OrL50AKS+wmdV3RtQ$wHanSsHZmpTaOZfEjbHmbRlb25aspRBQ6tnBR723Zqk";

    #[tokio::test]
    async fn verifies_hashes_stored_by_older_versions() {
        assert!(verify_password("correct horse battery staple".into(), STORED.into()).await);
        assert!(!verify_password("wrong password".into(), STORED.into()).await);
    }

    #[tokio::test]
    async fn hashes_and_verifies_again() {
        let hash = hash_password("another password".into()).await.unwrap();
        assert!(verify_password("another password".into(), hash).await);
    }
}
