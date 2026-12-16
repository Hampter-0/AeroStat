//! API keys for scripts and tools. A key is "aerostat_" and 64 hex
//! characters. Only its SHA-256 is saved, like session tokens. Each key has
//! scopes that say what it may read.

use axum::http::HeaderMap;
use sqlx::PgPool;

pub const PREFIX: &str = "aerostat_";

/// Reads /metrics.
pub const METRICS: &str = "metrics";
/// Reads the status API while the status page is private.
pub const STATUS: &str = "status";
pub const SCOPES: [&str; 2] = [METRICS, STATUS];

/// A new key. The first part goes in the panel list, the rest is only shown
/// once.
pub fn new_key() -> String {
    format!("{PREFIX}{}", crate::subscribers::new_token())
}

/// The start of a key, enough to recognise it.
pub fn shown_prefix(key: &str) -> String {
    key.chars().take(PREFIX.len() + 6).collect()
}

/// The key from "Authorization: Bearer …", which Prometheus sends with
/// `authorization: credentials:` in its scrape config.
pub fn from_headers(headers: &HeaderMap) -> Option<String> {
    let value = headers.get("authorization")?.to_str().ok()?.trim();
    value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))
        .map(|token| token.trim().to_string())
}

fn looks_valid(key: &str) -> bool {
    key.len() == PREFIX.len() + 64
        && key.starts_with(PREFIX)
        && key[PREFIX.len()..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether the request carries a key that exists, has not expired and has
/// `scope`. Marks the key as used, at most once a minute.
pub async fn check(db: &PgPool, headers: &HeaderMap, scope: &str) -> bool {
    let Some(key) = from_headers(headers) else {
        return false;
    };
    if !looks_valid(&key) {
        return false;
    }
    let found: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM api_keys WHERE key_hash = $1 AND $2 = ANY(scopes) AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(crate::auth::hash_token(&key))
    .bind(scope)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some((id,)) = found else {
        return false;
    };
    let _ = sqlx::query(
        "UPDATE api_keys SET last_used_at = now() WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')",
    )
    .bind(id)
    .execute(db)
    .await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn reads_bearer() {
        let key = new_key();
        assert!(looks_valid(&key));
        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {key}")).unwrap(),
        );
        assert_eq!(from_headers(&headers).as_deref(), Some(key.as_str()));
        headers.insert("authorization", HeaderValue::from_static("Basic abc"));
        assert_eq!(from_headers(&headers), None);
        assert!(!looks_valid("aerostat_xyz"));
        assert_eq!(shown_prefix(&key).len(), PREFIX.len() + 6);
    }
}
