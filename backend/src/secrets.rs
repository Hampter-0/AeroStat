//! Secrets made once by `aerostatus init-secrets` in a shared volume, so a new
//! install needs no openssl. A value set in the environment always wins.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Keeps the old name. It holds the keys of every install from before 0.48.
const ENV_FILE: &str = "aerostat.env";
const DB_PASSWORD_FILE: &str = "db_password";
const DEFAULT_DIR: &str = "/secrets";

fn dir() -> PathBuf {
    match std::env::var("SECRETS_DIR") {
        Ok(dir) if !dir.trim().is_empty() => PathBuf::from(dir.trim()),
        _ => PathBuf::from(DEFAULT_DIR),
    }
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub(crate) fn random_bytes(count: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; count];
    rand::fill(&mut bytes[..]);
    bytes
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Percent-encodes everything but unreserved characters, for the password
/// in a database URL.
fn url_part(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn read_env_file(path: &Path) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return values;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    values
}

/// Writes the secrets that are still missing. Run by the init container
/// before Postgres and AeroStatus start.
pub fn init(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;

    // DB_PASSWORD from .env wins, so installs from before 0.36 keep theirs.
    let password_path = dir.join(DB_PASSWORD_FILE);
    let saved_password = std::fs::read_to_string(&password_path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    let password = match (env_value("DB_PASSWORD"), saved_password) {
        (Some(password), _) => password,
        (None, Some(password)) => password,
        (None, None) => hex::encode(random_bytes(24)),
    };
    std::fs::write(&password_path, &password)?;

    let env_path = dir.join(ENV_FILE);
    let mut values = read_env_file(&env_path);
    values
        .entry("SECRET_KEY".into())
        .or_insert_with(|| hex::encode(random_bytes(32)));
    values
        .entry("NEXT_SERVER_ACTIONS_ENCRYPTION_KEY".into())
        .or_insert_with(|| base64(&random_bytes(32)));
    let user = env_value("DB_USER").unwrap_or_else(|| "aerostat".into());
    let name = env_value("DB_NAME").unwrap_or_else(|| "aerostat".into());
    values.insert(
        "DATABASE_URL".into(),
        format!(
            "postgres://{}:{}@postgres:5432/{}",
            url_part(&user),
            url_part(&password),
            url_part(&name)
        ),
    );

    let mut text = String::from("# Made by aerostatus init-secrets. Values in .env win.\n");
    for (key, value) in &values {
        text.push_str(&format!("{key}={value}\n"));
    }
    std::fs::write(&env_path, text)?;
    set_readable(&password_path);
    set_readable(&env_path);
    println!("Secrets are ready in {}", dir.display());
    Ok(())
}

#[cfg(unix)]
fn set_readable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644));
}

#[cfg(not(unix))]
fn set_readable(_path: &Path) {}

/// A setting from the environment, or else from the secrets file.
pub fn var(name: &str) -> Option<String> {
    if let Some(value) = env_value(name) {
        return Some(value);
    }
    read_env_file(&dir().join(ENV_FILE))
        .remove(name)
        .filter(|value| !value.is_empty())
}

pub fn default_dir() -> PathBuf {
    dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0u8; 32]).len(), 44);
    }

    #[test]
    fn passwords_are_escaped_in_urls() {
        assert_eq!(url_part("ab-c_1"), "ab-c_1");
        assert_eq!(url_part("p@ss:w/rd"), "p%40ss%3Aw%2Frd");
    }
}
