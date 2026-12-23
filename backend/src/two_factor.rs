//! Two-factor sign-in helpers: the authenticator app secret (stored encrypted
//! with SECRET_KEY), one-time codes and recovery codes.

use std::sync::OnceLock;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm, Builder, Secret, Totp};

/// Each code is valid for 30 seconds; one step either side is accepted for clock drift.
const STEP_SECONDS: u64 = 30;
const RECOVERY_ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
pub const RECOVERY_CODE_COUNT: usize = 10;

static SECRET_KEY: OnceLock<Option<[u8; 32]>> = OnceLock::new();

pub fn init(key: Option<[u8; 32]>) {
    let _ = SECRET_KEY.set(key);
}

/// Without SECRET_KEY the authenticator app can't be set up; email codes still work.
pub fn app_available() -> bool {
    matches!(SECRET_KEY.get(), Some(Some(_)))
}

fn cipher() -> anyhow::Result<Aes256Gcm> {
    match SECRET_KEY.get() {
        Some(Some(key)) => Ok(Aes256Gcm::new_from_slice(key).map_err(|e| anyhow::anyhow!("{e}"))?),
        _ => anyhow::bail!("SECRET_KEY is not set"),
    }
}

pub fn encrypt(plain: &[u8]) -> anyhow::Result<String> {
    seal(&cipher()?, plain)
}

/// Fails when SECRET_KEY changed since the value was stored.
pub fn decrypt(text: &str) -> anyhow::Result<Vec<u8>> {
    open(&cipher()?, text)
}

fn seal(cipher: &Aes256Gcm, plain: &[u8]) -> anyhow::Result<String> {
    let mut nonce = [0u8; 12];
    rand::fill(&mut nonce[..]);
    let sealed = cipher
        .encrypt(&Nonce::from(nonce), plain)
        .map_err(|_| anyhow::anyhow!("could not encrypt"))?;
    Ok(format!("v1:{}{}", hex::encode(nonce), hex::encode(sealed)))
}

fn open(cipher: &Aes256Gcm, text: &str) -> anyhow::Result<Vec<u8>> {
    let Some(body) = text.strip_prefix("v1:") else {
        anyhow::bail!("unknown format");
    };
    let bytes = hex::decode(body)?;
    if bytes.len() < 13 {
        anyhow::bail!("too short");
    }
    let (nonce, sealed) = bytes.split_at(12);
    let nonce = Nonce::try_from(nonce).map_err(|_| anyhow::anyhow!("bad nonce"))?;
    cipher
        .decrypt(&nonce, sealed)
        .map_err(|_| anyhow::anyhow!("SECRET_KEY changed or the value is damaged"))
}

pub fn new_secret() -> Vec<u8> {
    Secret::generate().as_bytes().to_vec()
}

/// The issuer and account name can't contain ':' in an otpauth link.
fn label(text: &str) -> String {
    text.replace(':', " ")
}

pub fn totp(secret: Vec<u8>, issuer: &str, account: &str) -> anyhow::Result<Totp> {
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(STEP_SECONDS)
        .with_secret(secret)
        .with_issuer(Some(label(issuer)))
        .with_account_name(label(account))
        .build()
        .map_err(|e| anyhow::anyhow!("{e:?}"))
}

/// Returns the time step the code belongs to, if it is right and newer than
/// the last one used. Comparing in constant time keeps timing from leaking it.
pub fn check_app_code(totp: &Totp, code: &str, last_step: Option<i64>) -> Option<i64> {
    let code = code.trim().replace(' ', "");
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let now = chrono::Utc::now().timestamp() as u64;
    let current = now / STEP_SECONDS;
    let mut matched = None;
    for step in [current - 1, current, current + 1] {
        let expected = totp.generate(step * STEP_SECONDS).to_string();
        if constant_eq(expected.as_bytes(), code.as_bytes()) {
            matched = Some(step as i64);
        }
    }
    let step = matched?;
    if let Some(last) = last_step {
        if step <= last {
            return None;
        }
    }
    Some(step)
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Six digits for a code sent by email.
pub fn new_email_code() -> String {
    format!("{:06}", rand::random_range(0..1_000_000))
}

pub fn hash_code(code: &str) -> String {
    let normalized: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    hex::encode(Sha256::digest(normalized.as_bytes()))
}

pub fn codes_match(code: &str, hash: &str) -> bool {
    constant_eq(hash_code(code).as_bytes(), hash.as_bytes())
}

/// Ten codes like "k7m2p-x9qrt-4vbn" with their hashes; only the hashes are stored.
pub fn new_recovery_codes() -> Vec<(String, String)> {
    (0..RECOVERY_CODE_COUNT)
        .map(|_| {
            let chars: String = (0..15)
                .map(|_| RECOVERY_ALPHABET[rand::random_range(0..RECOVERY_ALPHABET.len())] as char)
                .collect();
            let code = format!("{}-{}-{}", &chars[0..5], &chars[5..10], &chars[10..15]);
            let hash = hash_code(&code);
            (code, hash)
        })
        .collect()
}

/// Recovery codes have 15 letters and digits, app and email codes 6 digits.
pub fn looks_like_recovery_code(code: &str) -> bool {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).count() == 15
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with aes-gcm 0.10. Secrets stored by older versions must keep
    // opening after a library update, or every authenticator app breaks.
    const STORED: &str = "v1:bae9c5447ab3ac56679383a9d1980a949b4546db2d63a3cfa63af961e665c1cff00853853d689dfe84b3592e0161dc0511dbce9cacadaa39";

    fn test_cipher() -> Aes256Gcm {
        Aes256Gcm::new_from_slice(&[7u8; 32]).unwrap()
    }

    #[test]
    fn opens_secrets_stored_by_older_versions() {
        let plain = open(&test_cipher(), STORED).unwrap();
        assert_eq!(plain, b"JBSWY3DPEHPK3PXP-test-secret");
    }

    #[test]
    fn seals_and_opens_again() {
        let sealed = seal(&test_cipher(), b"secret").unwrap();
        assert_eq!(open(&test_cipher(), &sealed).unwrap(), b"secret");
    }

    #[test]
    fn refuses_another_key() {
        let other = Aes256Gcm::new_from_slice(&[8u8; 32]).unwrap();
        assert!(open(&other, STORED).is_err());
    }

    // The RFC 6238 test secret. Authenticator apps set up before a library
    // update must keep producing codes that match, so these must never change.
    fn test_totp() -> Totp {
        totp(b"12345678901234567890".to_vec(), "AeroStatus", "alex").unwrap()
    }

    #[test]
    fn app_codes_match_the_standard() {
        let totp = test_totp();
        assert_eq!(totp.generate(59).to_string(), "287082");
        assert_eq!(totp.generate(1111111109).to_string(), "081804");
        assert_eq!(totp.generate(1234567890).to_string(), "005924");
        assert_eq!(totp.generate(2000000000).to_string(), "279037");
    }

    #[test]
    fn setup_link_stays_the_same() {
        assert_eq!(
            test_totp().to_url().unwrap(),
            "otpauth://totp/AeroStatus:alex?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=AeroStatus"
        );
    }

    #[test]
    fn accepts_the_current_code_once() {
        let totp = test_totp();
        let now = chrono::Utc::now().timestamp() as u64;
        let code = totp.generate(now).to_string();
        let step = check_app_code(&totp, &code, None).expect("current code is accepted");
        assert!(check_app_code(&totp, &code, Some(step)).is_none());
        assert!(check_app_code(&totp, "12345", None).is_none());
    }

    #[test]
    fn makes_codes_of_the_right_shape() {
        assert_eq!(new_email_code().len(), 6);
        assert!(new_email_code().chars().all(|c| c.is_ascii_digit()));
        let codes = new_recovery_codes();
        assert_eq!(codes.len(), RECOVERY_CODE_COUNT);
        for (code, hash) in codes {
            assert!(looks_like_recovery_code(&code));
            assert!(codes_match(&code, &hash));
        }
        assert_eq!(new_secret().len(), 20);
    }

    #[test]
    fn code_hashes_stay_the_same() {
        assert_eq!(
            hash_code("123456"),
            "8d969eef6ecad3c29a3a629280e686cf0c3f5d5a86aff3ca12020c923adc6c92"
        );
    }
}
