//! Sending email over SMTP. The settings come from Settings → Email in the
//! panel, or from the environment when nothing is set there. A password set
//! in the panel is stored encrypted with SECRET_KEY and never sent back.

use std::collections::HashMap;
use std::env;
use std::fmt;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone, Copy, PartialEq)]
pub enum Encryption {
    /// TLS from the first byte, usually port 465.
    Tls,
    /// Plain connection upgraded with STARTTLS, usually port 587.
    StartTls,
    /// No encryption at all. Only for a mail server on the same machine.
    None,
}

impl Encryption {
    pub fn label(self) -> &'static str {
        match self {
            Encryption::Tls => "tls",
            Encryption::StartTls => "starttls",
            Encryption::None => "none",
        }
    }
}

#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub encryption: Encryption,
    pub username: Option<String>,
    password: Option<String>,
    pub from_address: Address,
    pub from_name: Option<String>,
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("encryption", &self.encryption.label())
            .field("username", &self.username)
            .field("password_set", &self.password.is_some())
            .field("from_address", &self.from_address.to_string())
            .field("from_name", &self.from_name)
            .finish()
    }
}

fn var(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

impl SmtpConfig {
    /// `None` when SMTP_HOST is not set: email is simply off.
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        let Some(host) = var("SMTP_HOST") else {
            return Ok(None);
        };

        let port: Option<u16> = match var("SMTP_PORT") {
            Some(text) => Some(
                text.parse()
                    .map_err(|_| anyhow::anyhow!("SMTP_PORT must be a port number"))?,
            ),
            None => None,
        };
        let encryption = match var("SMTP_ENCRYPTION")
            .map(|text| text.to_lowercase())
            .as_deref()
        {
            Some("tls" | "ssl") => Encryption::Tls,
            Some("starttls") => Encryption::StartTls,
            Some("none") => Encryption::None,
            Some(other) => {
                anyhow::bail!("SMTP_ENCRYPTION must be tls, starttls or none, not '{other}'")
            }
            None if port == Some(465) => Encryption::Tls,
            None => Encryption::StartTls,
        };
        let port = port.unwrap_or(match encryption {
            Encryption::Tls => 465,
            Encryption::StartTls => 587,
            Encryption::None => 25,
        });

        let username = var("SMTP_USERNAME");
        let password = env::var("SMTP_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty());

        let from_text = var("SMTP_FROM_ADDRESS")
            .or_else(|| username.clone().filter(|name| name.contains('@')))
            .ok_or_else(|| {
                anyhow::anyhow!("Set SMTP_FROM_ADDRESS, the address emails are sent from")
            })?;
        let from_address: Address = from_text
            .parse()
            .map_err(|_| anyhow::anyhow!("SMTP_FROM_ADDRESS is not a valid email address"))?;

        Ok(Some(Self {
            host,
            port,
            encryption,
            username,
            password,
            from_address,
            from_name: var("SMTP_FROM_NAME"),
        }))
    }

    pub fn password_set(&self) -> bool {
        self.password.is_some()
    }

    /// The settings saved in the panel. None when no host is saved there.
    fn from_settings(values: &HashMap<String, String>) -> anyhow::Result<Option<Self>> {
        let get = |key: &str| {
            values
                .get(key)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let Some(host) = get(HOST) else {
            return Ok(None);
        };
        let encryption = parse_encryption(get(ENCRYPTION).as_deref())?;
        let port = match get(PORT) {
            Some(text) => text
                .parse()
                .map_err(|_| anyhow::anyhow!("The port must be a number"))?,
            None => default_port(encryption),
        };
        let password = match get(PASSWORD) {
            Some(sealed) => Some(String::from_utf8(crate::two_factor::decrypt(&sealed)?)?),
            None => None,
        };
        let username = get(USERNAME);
        let from_text = get(FROM_ADDRESS)
            .or_else(|| username.clone().filter(|name| name.contains('@')))
            .ok_or_else(|| anyhow::anyhow!("Set the address emails are sent from"))?;
        Ok(Some(Self {
            host,
            port,
            encryption,
            username,
            password,
            from_address: from_text
                .parse()
                .map_err(|_| anyhow::anyhow!("The from address is not a valid email address"))?,
            from_name: get(FROM_NAME),
        }))
    }
}

pub const HOST: &str = "smtp_host";
pub const PORT: &str = "smtp_port";
pub const ENCRYPTION: &str = "smtp_encryption";
pub const USERNAME: &str = "smtp_username";
pub const PASSWORD: &str = "smtp_password";
pub const FROM_ADDRESS: &str = "smtp_from_address";
pub const FROM_NAME: &str = "smtp_from_name";
pub const DISABLED: &str = "mail_disabled";
pub fn parse_encryption(text: Option<&str>) -> anyhow::Result<Encryption> {
    match text.map(str::to_lowercase).as_deref() {
        Some("tls" | "ssl") | None => Ok(Encryption::Tls),
        Some("starttls") => Ok(Encryption::StartTls),
        Some("none") => Ok(Encryption::None),
        Some(other) => anyhow::bail!("Encryption must be tls, starttls or none, not '{other}'"),
    }
}

pub fn default_port(encryption: Encryption) -> u16 {
    match encryption {
        Encryption::Tls => 465,
        Encryption::StartTls => 587,
        Encryption::None => 25,
    }
}

/// Where the settings in use come from.
#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Panel,
    Env,
    None,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Panel => "panel",
            Source::Env => "env",
            Source::None => "none",
        }
    }
}

struct Active {
    config: Option<SmtpConfig>,
    source: Source,
    disabled: bool,
}

static ENV_CONFIG: OnceLock<Option<SmtpConfig>> = OnceLock::new();
static ACTIVE: RwLock<Option<Active>> = RwLock::new(None);

pub fn init(config: Option<SmtpConfig>) {
    let source = if config.is_some() {
        Source::Env
    } else {
        Source::None
    };
    let _ = ENV_CONFIG.set(config.clone());
    if let Ok(mut active) = ACTIVE.write() {
        *active = Some(Active {
            config,
            source,
            disabled: false,
        });
    }
}

/// Loads the settings from the panel again, after startup and after a save.
pub async fn reload(db: &sqlx::PgPool) {
    let values = crate::site_settings::all(db).await.unwrap_or_default();
    let disabled = values.get(DISABLED).map(|v| v == "true").unwrap_or(false);
    let env_config = ENV_CONFIG.get().cloned().flatten();
    let (config, source) = match SmtpConfig::from_settings(&values) {
        Ok(Some(config)) => (Some(config), Source::Panel),
        Ok(None) => match env_config {
            Some(config) => (Some(config), Source::Env),
            None => (None, Source::None),
        },
        Err(e) => {
            tracing::warn!("The email settings in the panel can't be used: {e:#}");
            match env_config {
                Some(config) => (Some(config), Source::Env),
                None => (None, Source::None),
            }
        }
    };
    if let Ok(mut active) = ACTIVE.write() {
        *active = Some(Active {
            config,
            source,
            disabled,
        });
    }
}

/// The settings in use, or None when email is off or turned off.
pub fn config() -> Option<SmtpConfig> {
    let active = ACTIVE.read().ok()?;
    let active = active.as_ref()?;
    if active.disabled {
        return None;
    }
    active.config.clone()
}

/// The settings even when mail is turned off, for the panel.
pub fn current() -> (Option<SmtpConfig>, Source, bool) {
    match ACTIVE.read() {
        Ok(active) => match active.as_ref() {
            Some(active) => (active.config.clone(), active.source, active.disabled),
            None => (None, Source::None, false),
        },
        Err(_) => (None, Source::None, false),
    }
}

/// The password from the environment, to carry over when the settings move
/// to the panel.
pub fn env_password() -> Option<String> {
    ENV_CONFIG
        .get()
        .cloned()
        .flatten()
        .and_then(|config| config.password)
}

/// Whether the environment has SMTP settings, shown as the fallback.
pub fn env_configured() -> bool {
    ENV_CONFIG.get().map(Option::is_some).unwrap_or(false)
}

pub fn is_valid_address(text: &str) -> bool {
    text.parse::<Address>().is_ok()
}

/// The src the email layout uses for the logo. The logo goes along inside the
/// email, so it shows right away, also when a mail app blocks images from
/// the web.
pub const LOGO_SRC: &str = "cid:logo";

struct InlineLogo {
    version: i64,
    content_type: String,
    bytes: Vec<u8>,
}

static INLINE_LOGO: RwLock<Option<InlineLogo>> = RwLock::new(None);

/// The logo version that is ready to go along with emails.
pub fn inline_logo_version() -> Option<i64> {
    INLINE_LOGO
        .read()
        .ok()
        .and_then(|logo| logo.as_ref().map(|logo| logo.version))
}

pub fn set_inline_logo(version: i64, content_type: String, bytes: Vec<u8>) {
    if let Ok(mut logo) = INLINE_LOGO.write() {
        *logo = Some(InlineLogo {
            version,
            content_type,
            bytes,
        });
    }
}

fn inline_logo() -> Option<(String, Vec<u8>)> {
    INLINE_LOGO.read().ok().and_then(|logo| {
        logo.as_ref()
            .map(|logo| (logo.content_type.clone(), logo.bytes.clone()))
    })
}

#[derive(serde::Deserialize)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub html: String,
    pub text: String,
    /// Used as sender name when SMTP_FROM_NAME is not set.
    pub site_name: String,
    /// An unsubscribe address for mail to subscribers. Mail apps then show
    /// their own Unsubscribe button, which posts to it (RFC 8058).
    #[serde(default)]
    pub unsubscribe: Option<String>,
}

/// Sends one email. Errors carry the mail server's answer, so the test button
/// can show why it failed.
pub async fn send(email: Email) -> anyhow::Result<()> {
    let Some(config) = config() else {
        anyhow::bail!("Email is not set up");
    };

    let from_name = config.from_name.clone().unwrap_or(email.site_name);
    let to: Mailbox = email
        .to
        .parse()
        .map_err(|_| anyhow::anyhow!("'{}' is not a valid email address", email.to))?;
    let uses_logo = email.html.contains(LOGO_SRC);
    let text = SinglePart::builder()
        .header(ContentType::TEXT_PLAIN)
        .body(email.text);
    let html = SinglePart::builder()
        .header(ContentType::TEXT_HTML)
        .body(email.html);
    let body = match inline_logo().filter(|_| uses_logo) {
        Some((content_type, bytes)) => {
            let content_type =
                ContentType::parse(&content_type).unwrap_or(ContentType::parse("image/png")?);
            MultiPart::alternative().singlepart(text).multipart(
                MultiPart::related().singlepart(html).singlepart(
                    Attachment::new_inline("logo".to_string()).body(bytes, content_type),
                ),
            )
        }
        None => MultiPart::alternative().singlepart(text).singlepart(html),
    };
    let mut message = Message::builder()
        .from(Mailbox::new(Some(from_name), config.from_address.clone()))
        .to(to)
        .subject(email.subject);
    if let Some(url) = &email.unsubscribe {
        message = message
            .raw_header(HeaderValue::new(
                HeaderName::new_from_ascii_str("List-Unsubscribe"),
                format!("<{url}>"),
            ))
            .raw_header(HeaderValue::new(
                HeaderName::new_from_ascii_str("List-Unsubscribe-Post"),
                "List-Unsubscribe=One-Click".to_string(),
            ));
    }
    let message = message.multipart(body)?;

    let builder = match config.encryption {
        Encryption::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?,
        Encryption::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?,
        Encryption::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
    };
    let mut builder = builder
        .port(config.port)
        .timeout(Some(Duration::from_secs(20)));
    if let (Some(username), Some(password)) = (&config.username, &config.password) {
        builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
    }

    builder.build().send(message).await?;
    Ok(())
}
