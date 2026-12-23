use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::services::checker::{
    check_service, identity_from_pem, json_pointer, parse_headers, CheckableService, AUTH_TYPES,
    CHECK_COLUMNS, CHECK_TYPES, DNS_RECORD_TYPES, HTTP_METHODS,
};
use crate::services::exporters;
use crate::state::AppState;

const PERMISSION: &str = "services";
const MIN_INTERVAL: i32 = 30;
const MAX_INTERVAL: i32 = 86_400;
const MAX_CERT_DAYS: i32 = 90;
const MAX_HEADERS_CHARS: usize = 8_000;
const MAX_BODY_CHARS: usize = 65_536;
const MAX_SECRET_CHARS: usize = 2_000;
const MAX_PEM_CHARS: usize = 20_000;
const PROXY_SCHEMES: [&str; 4] = ["http", "https", "socks5", "socks5h"];

#[derive(Serialize, sqlx::FromRow)]
pub struct GroupRow {
    id: String,
    name: String,
    sort_order: i32,
    notify_together: bool,
    resend_minutes: Option<i32>,
    show_on_page: bool,
    open_by_default: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ServiceRow {
    id: String,
    name: String,
    check_type: String,
    url: String,
    group_id: Option<String>,
    expected_status: Vec<i32>,
    keyword: Option<String>,
    keyword_absent: bool,
    dns_record_type: Option<String>,
    dns_expected: Option<String>,
    cert_warn_days: Option<i32>,
    cert_expires_at: Option<chrono::DateTime<chrono::Utc>>,
    check_interval_seconds: i32,
    sort_order: i32,
    docker_host_id: Option<i64>,
    slow_above_ms: Option<i32>,
    http_method: String,
    /// Only for people who may edit services, since headers often hold keys.
    http_headers: Option<String>,
    http_body: Option<String>,
    auth_type: String,
    auth_username: Option<String>,
    /// The password or token itself never leaves the server.
    has_auth_secret: bool,
    ignore_tls: bool,
    timeout_seconds: i32,
    max_redirects: i32,
    upside_down: bool,
    down_after_checks: Option<i32>,
    retry_interval_seconds: Option<i32>,
    paused_at: Option<chrono::DateTime<chrono::Utc>>,
    json_path: Option<String>,
    json_expected: Option<String>,
    /// Only for people who may edit services, a proxy can hold a password.
    http_proxy: Option<String>,
    client_cert: Option<String>,
    /// The key itself never leaves the server.
    has_client_key: bool,
    use_tls: bool,
    probe_query: Option<String>,
    cpu_limit: Option<i32>,
    memory_limit: Option<i32>,
    disk_limit: Option<i32>,
    temperature_limit: Option<i32>,
    /// Only for people who may edit services, an address can hold a password.
    extra_exporters: Option<String>,
    /// The figures visitors see on the status page.
    public_figures: Vec<String>,
    /// The limits this server is over right now, in words.
    server_warnings: Vec<String>,
    /// The secret of the push URL, only for people who may edit services.
    push_token: Option<String>,
    last_push_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Which channels it sends to. None is every channel.
    notify_channels: Option<Vec<String>>,
    resend_minutes: Option<i32>,
    description: Option<String>,
    public_link: Option<String>,
    show_on_page: bool,
    /// The extra status pages it is on.
    page_ids: Vec<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PageChoice {
    id: i64,
    name: String,
}

#[derive(Serialize)]
pub struct ServicesResponse {
    groups: Vec<GroupRow>,
    services: Vec<ServiceRow>,
    /// The extra status pages a service can be on.
    pages: Vec<PageChoice>,
}

#[derive(Deserialize)]
pub struct ServiceBody {
    name: String,
    #[serde(default = "default_check_type")]
    check_type: String,
    url: String,
    group_id: Option<String>,
    #[serde(default)]
    expected_status: Vec<i32>,
    #[serde(default)]
    keyword: Option<String>,
    #[serde(default)]
    keyword_absent: bool,
    #[serde(default)]
    dns_record_type: Option<String>,
    #[serde(default)]
    dns_expected: Option<String>,
    #[serde(default)]
    cert_warn_days: Option<i32>,
    #[serde(default)]
    docker_host_id: Option<i64>,
    #[serde(default)]
    slow_above_ms: Option<i32>,
    check_interval_seconds: i32,
    #[serde(default = "default_method")]
    http_method: String,
    #[serde(default)]
    http_headers: Option<String>,
    #[serde(default)]
    http_body: Option<String>,
    #[serde(default = "default_auth_type")]
    auth_type: String,
    #[serde(default)]
    auth_username: Option<String>,
    /// A new password or token. Empty keeps the saved one.
    #[serde(default)]
    auth_secret: Option<String>,
    #[serde(default)]
    ignore_tls: bool,
    #[serde(default = "default_timeout")]
    timeout_seconds: i32,
    #[serde(default = "default_redirects")]
    max_redirects: i32,
    #[serde(default)]
    upside_down: bool,
    #[serde(default)]
    down_after_checks: Option<i32>,
    #[serde(default)]
    retry_interval_seconds: Option<i32>,
    #[serde(default)]
    json_path: Option<String>,
    #[serde(default)]
    json_expected: Option<String>,
    #[serde(default)]
    http_proxy: Option<String>,
    #[serde(default)]
    client_cert: Option<String>,
    /// A new private key. Empty keeps the saved one.
    #[serde(default)]
    client_key: Option<String>,
    #[serde(default)]
    use_tls: bool,
    /// An SNMP OID, an MQTT topic or a gRPC service name.
    #[serde(default)]
    probe_query: Option<String>,
    #[serde(default)]
    cpu_limit: Option<i32>,
    #[serde(default)]
    memory_limit: Option<i32>,
    #[serde(default)]
    disk_limit: Option<i32>,
    #[serde(default)]
    temperature_limit: Option<i32>,
    #[serde(default)]
    extra_exporters: Option<String>,
    #[serde(default)]
    public_figures: Vec<String>,
    /// Left out or null sends to every channel.
    #[serde(default)]
    notify_channels: Option<Vec<String>>,
    #[serde(default)]
    resend_minutes: Option<i32>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    public_link: Option<String>,
    #[serde(default = "default_true")]
    show_on_page: bool,
    /// The extra status pages it is on. Left out keeps them as they are.
    #[serde(default)]
    page_ids: Option<Vec<i64>>,
}

fn default_true() -> bool {
    true
}

fn default_check_type() -> String {
    "http".to_string()
}

fn default_method() -> String {
    "GET".to_string()
}

fn default_auth_type() -> String {
    "none".to_string()
}

fn default_timeout() -> i32 {
    10
}

fn default_redirects() -> i32 {
    crate::services::address_guard::DEFAULT_REDIRECTS as i32
}

/// A service body after checking, with only the fields its type uses.
struct CleanService {
    name: String,
    check_type: String,
    url: String,
    expected_status: Vec<i32>,
    keyword: Option<String>,
    keyword_absent: bool,
    dns_record_type: Option<String>,
    dns_expected: Option<String>,
    cert_warn_days: Option<i32>,
    docker_host_id: Option<i64>,
    slow_above_ms: Option<i32>,
    http_method: String,
    http_headers: Option<String>,
    http_body: Option<String>,
    auth_type: String,
    auth_username: Option<String>,
    /// The new password or token, already encrypted. None keeps the saved one.
    auth_secret: Option<String>,
    ignore_tls: bool,
    timeout_seconds: i32,
    max_redirects: i32,
    upside_down: bool,
    down_after_checks: Option<i32>,
    retry_interval_seconds: Option<i32>,
    json_path: Option<String>,
    json_expected: Option<String>,
    http_proxy: Option<String>,
    client_cert: Option<String>,
    /// The new private key, already encrypted. None keeps the saved one.
    client_key: Option<String>,
    use_tls: bool,
    probe_query: Option<String>,
    cpu_limit: Option<i32>,
    memory_limit: Option<i32>,
    disk_limit: Option<i32>,
    temperature_limit: Option<i32>,
    extra_exporters: Option<String>,
    public_figures: Vec<String>,
    notify_channels: Option<Vec<String>>,
    resend_minutes: Option<i32>,
    description: Option<String>,
    public_link: Option<String>,
    show_on_page: bool,
}

#[derive(Deserialize)]
pub struct GroupBody {
    name: String,
    /// Left out when only renaming.
    notify_together: Option<bool>,
    resend_minutes: Option<i32>,
    show_on_page: Option<bool>,
    open_by_default: Option<bool>,
}

#[derive(Serialize)]
pub struct Created {
    id: String,
}

pub(super) fn clean_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::BadRequest("Name must be 1-100 characters".into()));
    }
    Ok(name.to_string())
}

fn clean_url(url: &str) -> Result<String, ApiError> {
    let url = url.trim();
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| ApiError::BadRequest("Enter a full URL, like https://example.com".into()))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(ApiError::BadRequest(
            "The URL must start with http:// or https://".into(),
        ));
    }
    Ok(url.to_string())
}

/// "host:port" for a TCP check, like db.example.com:5432 or [2001:db8::1]:22.
fn clean_tcp_target(target: &str) -> Result<String, ApiError> {
    let target = target.trim();
    let invalid = || ApiError::BadRequest("Enter a host and port, like db.example.com:5432".into());
    let (host, port) = target.rsplit_once(':').ok_or_else(invalid)?;
    let port: u16 = port.parse().map_err(|_| invalid())?;
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && !host.contains('/')
        && !host.contains(char::is_whitespace)
        && (!host.contains(':') || (host.starts_with('[') && host.ends_with(']')));
    if port == 0 || !host_ok {
        return Err(invalid());
    }
    Ok(target.to_string())
}

/// A host to reach: a domain name, an IP address or a single name like "db"
/// inside a Docker network, without a port.
fn clean_host(host: &str) -> Result<String, ApiError> {
    let host = host
        .trim()
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(host);
    }
    let valid = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        && host
            .split('.')
            .all(|label| !label.is_empty() && label.len() <= 63);
    if !valid {
        return Err(ApiError::BadRequest(
            "Enter a host name or IP address, like example.com".into(),
        ));
    }
    Ok(host)
}

/// A Docker container name or id.
fn clean_container(name: &str) -> Result<String, ApiError> {
    let name = name.trim().trim_start_matches('/');
    let valid = !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-');
    if !valid {
        return Err(ApiError::BadRequest(
            "Enter the container name, like my-app".into(),
        ));
    }
    Ok(name.to_string())
}

/// "host:port" for a database or game server; the usual port is added when
/// only a host is given.
fn clean_server(target: &str, default_port: u16) -> Result<String, ApiError> {
    let target = target.trim();
    let has_port = match target.rsplit_once(':') {
        Some((host, port)) => {
            port.parse::<u16>().is_ok() && (!host.contains(':') || host.ends_with(']'))
        }
        None => false,
    };
    if has_port {
        return clean_tcp_target(target);
    }
    let host = clean_host(target).map_err(|_| {
        ApiError::BadRequest("Enter a host, or a host and port, like db.example.com:5432".into())
    })?;
    if host.contains(':') {
        return clean_tcp_target(&format!("[{host}]:{default_port}"));
    }
    clean_tcp_target(&format!("{host}:{default_port}"))
}

/// A domain name for a DNS check, without http:// or a path.
fn clean_dns_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim().trim_end_matches('.').to_lowercase();
    let valid = !name.is_empty()
        && name.len() <= 253
        && name.contains('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        && name
            .split('.')
            .all(|label| !label.is_empty() && label.len() <= 63);
    if !valid {
        return Err(ApiError::BadRequest(
            "Enter a domain name, like example.com".into(),
        ));
    }
    Ok(name)
}

fn clean_text(value: Option<String>, max: usize, what: &str) -> Result<Option<String>, ApiError> {
    let Some(value) = value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
    else {
        return Ok(None);
    };
    if value.chars().count() > max {
        return Err(ApiError::BadRequest(format!(
            "The {what} can be at most {max} characters"
        )));
    }
    Ok(Some(value))
}

fn clean_service(body: ServiceBody) -> Result<CleanService, ApiError> {
    let name = clean_name(&body.name)?;
    let check_type = body.check_type.trim().to_lowercase();
    if !CHECK_TYPES.contains(&check_type.as_str()) {
        return Err(ApiError::BadRequest(
            "Pick one of the listed check types".into(),
        ));
    }
    check_interval(body.check_interval_seconds)?;
    if !(1..=60).contains(&body.timeout_seconds) {
        return Err(ApiError::BadRequest(
            "The timeout must be between 1 and 60 seconds".into(),
        ));
    }
    if body.timeout_seconds > body.check_interval_seconds {
        return Err(ApiError::BadRequest(
            "The timeout can't be longer than the check interval".into(),
        ));
    }
    if let Some(count) = body.down_after_checks {
        if !(1..=10).contains(&count) {
            return Err(ApiError::BadRequest(
                "Down after must be between 1 and 10 failed checks".into(),
            ));
        }
    }
    if let Some(retry) = body.retry_interval_seconds {
        if retry < 20 || retry > body.check_interval_seconds {
            return Err(ApiError::BadRequest(
                "The retry interval must be at least 20 seconds and not longer than the check interval".into(),
            ));
        }
    }

    let notify_channels = match body.notify_channels.clone() {
        None => None,
        Some(list) => {
            let mut picked: Vec<String> = Vec::new();
            for channel in list {
                if !crate::notifications::CHANNELS.contains(&channel.as_str()) {
                    return Err(ApiError::BadRequest(format!("Unknown channel: {channel}")));
                }
                if !picked.contains(&channel) {
                    picked.push(channel);
                }
            }
            Some(picked)
        }
    };
    let resend_minutes = body.resend_minutes.filter(|minutes| *minutes > 0);
    if resend_minutes.is_some_and(|minutes| minutes > 1440) {
        return Err(ApiError::BadRequest(
            "Resend can be at most every 1440 minutes (a day).".into(),
        ));
    }

    let description = body
        .description
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    if description
        .as_ref()
        .is_some_and(|text| text.chars().count() > 500)
    {
        return Err(ApiError::BadRequest(
            "The description can be at most 500 characters".into(),
        ));
    }
    let public_link = match body
        .public_link
        .as_deref()
        .map(str::trim)
        .filter(|link| !link.is_empty())
    {
        Some(link) if link.len() > 2000 => {
            return Err(ApiError::BadRequest("The link is too long".into()))
        }
        Some(link) => Some(clean_url(link)?),
        None => None,
    };

    let mut clean = CleanService {
        name,
        check_type: check_type.clone(),
        url: String::new(),
        expected_status: vec![200],
        keyword: None,
        keyword_absent: false,
        dns_record_type: None,
        dns_expected: None,
        cert_warn_days: None,
        docker_host_id: None,
        slow_above_ms: None,
        http_method: "GET".to_string(),
        http_headers: None,
        http_body: None,
        auth_type: "none".to_string(),
        auth_username: None,
        auth_secret: None,
        ignore_tls: false,
        timeout_seconds: body.timeout_seconds,
        max_redirects: default_redirects(),
        upside_down: body.upside_down,
        down_after_checks: body.down_after_checks,
        retry_interval_seconds: body.retry_interval_seconds,
        json_path: None,
        json_expected: None,
        http_proxy: None,
        client_cert: None,
        client_key: None,
        use_tls: false,
        probe_query: None,
        cpu_limit: None,
        memory_limit: None,
        disk_limit: None,
        temperature_limit: None,
        extra_exporters: None,
        public_figures: Vec::new(),
        notify_channels,
        resend_minutes,
        description,
        public_link,
        show_on_page: body.show_on_page,
    };
    if let Some(limit) = body.slow_above_ms {
        if !(10..=60_000).contains(&limit) {
            return Err(ApiError::BadRequest(
                "The slow limit must be between 10 and 60000 ms".into(),
            ));
        }
        clean.slow_above_ms = Some(limit);
    }
    if check_type == "push" {
        clean.url = String::new();
        clean.upside_down = false;
    } else if check_type == "alert" {
        clean.url = String::new();
        clean.upside_down = false;
        clean.down_after_checks = Some(1);
    } else if check_type == "websocket" {
        clean.url = clean_websocket_url(&body.url)?;
        clean.expected_status = vec![101];
        clean_request(&body, &mut clean)?;
        clean.http_method = "GET".to_string();
        clean.http_body = None;
        clean.json_path = None;
        clean.json_expected = None;
    } else if check_type == "browser" {
        clean.url = clean_url(&body.url)?;
        clean.keyword = clean_text(body.keyword.clone(), 200, "keyword")?;
        clean.keyword_absent = clean.keyword.is_some() && body.keyword_absent;
    } else if check_type == "server" {
        clean_server_check(&body, &mut clean)?;
    } else if check_type == "tcp" {
        clean.url = clean_tcp_target(&body.url)?;
    } else if check_type == "ping" {
        clean.url = clean_host(&body.url)?;
    } else if check_type == "docker" {
        clean.url = clean_container(&body.url)?;
        clean.docker_host_id = body.docker_host_id;
    } else if let Some(port) = crate::services::probes::default_port(&check_type) {
        clean.url = clean_server(&body.url, port)?;
        clean_protocol(&body, &mut clean)?;
    } else if check_type == "dns" {
        clean.url = clean_dns_name(&body.url)?;
        let record = body
            .dns_record_type
            .unwrap_or_else(|| "A".to_string())
            .trim()
            .to_uppercase();
        if !DNS_RECORD_TYPES.contains(&record.as_str()) {
            return Err(ApiError::BadRequest(
                "Pick A, AAAA, CNAME, MX or TXT as the record type".into(),
            ));
        }
        clean.dns_record_type = Some(record);
        clean.dns_expected = clean_text(body.dns_expected, 255, "expected value")?;
    } else {
        clean.url = clean_url(&body.url)?;
        clean.expected_status = clean_statuses(&body.expected_status)?;
        clean.keyword = clean_text(body.keyword.clone(), 200, "keyword")?;
        clean.keyword_absent = clean.keyword.is_some() && body.keyword_absent;
        if clean.url.to_lowercase().starts_with("https://") {
            if let Some(days) = body.cert_warn_days {
                if !(1..=MAX_CERT_DAYS).contains(&days) {
                    return Err(ApiError::BadRequest(format!(
                        "Warn between 1 and {MAX_CERT_DAYS} days before the certificate runs out"
                    )));
                }
                clean.cert_warn_days = Some(days);
            }
        }
        clean_request(&body, &mut clean)?;
    }
    Ok(clean)
}

/// The options of the checks in `services::protocols`. A password, community,
/// shared secret or key is kept as a bearer secret when it has no username.
fn clean_protocol(body: &ServiceBody, clean: &mut CleanService) -> Result<(), ApiError> {
    let check_type = clean.check_type.as_str();
    if matches!(check_type, "mqtt" | "kafka" | "grpc" | "mongodb") {
        clean.use_tls = body.use_tls;
        clean.ignore_tls = body.use_tls && body.ignore_tls;
    }
    match check_type {
        "snmp" => {
            clean.probe_query = clean_text(body.probe_query.clone(), 200, "OID")?;
            let oid = clean.probe_query.as_deref();
            if oid.is_some_and(|oid| crate::services::protocols::encode_oid(oid).is_none()) {
                return Err(ApiError::BadRequest(
                    "Enter the OID as numbers with dots, like 1.3.6.1.2.1.1.3.0".into(),
                ));
            }
            clean.json_expected = clean_text(body.json_expected.clone(), 500, "expected value")?;
            clean.auth_type = "bearer".to_string();
        }
        "mqtt" => {
            clean.probe_query = clean_text(body.probe_query.clone(), 200, "topic")?;
            if clean.probe_query.is_some() {
                clean.keyword = clean_text(body.keyword.clone(), 200, "message text")?;
            }
            clean.auth_username = clean_text(body.auth_username.clone(), 200, "username")?;
            if clean.auth_username.is_some() {
                clean.auth_type = "basic".to_string();
            }
        }
        "grpc" => {
            clean.probe_query = clean_text(body.probe_query.clone(), 200, "service name")?;
        }
        "radius" => {
            clean.auth_username = clean_text(body.auth_username.clone(), 200, "username")?;
            clean.auth_type = "bearer".to_string();
        }
        "steam" => clean.auth_type = "bearer".to_string(),
        _ => {}
    }
    if clean.auth_type != "none" {
        clean.auth_secret = seal_secret(body)?;
    }
    Ok(())
}

/// The exporters of a server, how to sign in and the limits.
fn clean_server_check(body: &ServiceBody, clean: &mut CleanService) -> Result<(), ApiError> {
    clean.url = clean_exporter(&body.url)?;
    clean.upside_down = false;
    let mut extra: Vec<String> = Vec::new();
    for line in exporters::extra_addresses(body.extra_exporters.as_deref().unwrap_or("")) {
        let url = clean_exporter(line)?;
        if url != clean.url && !extra.contains(&url) {
            extra.push(url);
        }
    }
    if extra.len() > exporters::MAX_EXTRA {
        return Err(ApiError::BadRequest(format!(
            "Add at most {} more exporters",
            exporters::MAX_EXTRA
        )));
    }
    if !extra.is_empty() {
        clean.extra_exporters = Some(extra.join("\n"));
    }

    clean_sign_in(body, clean)?;
    clean.ignore_tls = body.ignore_tls;

    for (limit, what) in [
        (body.cpu_limit, "CPU"),
        (body.memory_limit, "memory"),
        (body.disk_limit, "disk"),
    ] {
        if limit.is_some_and(|limit| !(1..=100).contains(&limit)) {
            return Err(ApiError::BadRequest(format!(
                "The {what} limit must be between 1 and 100 percent"
            )));
        }
    }
    if body
        .temperature_limit
        .is_some_and(|limit| !(20..=150).contains(&limit))
    {
        return Err(ApiError::BadRequest(
            "The temperature limit must be between 20 and 150 °C".into(),
        ));
    }
    clean.cpu_limit = body.cpu_limit;
    clean.memory_limit = body.memory_limit;
    clean.disk_limit = body.disk_limit;
    clean.temperature_limit = body.temperature_limit;
    for figure in crate::routes::status::PUBLIC_FIGURES {
        if body.public_figures.iter().any(|chosen| chosen == figure) {
            clean.public_figures.push(figure.to_string());
        }
    }
    Ok(())
}

/// Exporters answer on /metrics, so "10.0.0.5:9100" is enough.
fn clean_exporter(address: &str) -> Result<String, ApiError> {
    let address = address.trim();
    let full = if address.contains("://") {
        address.to_string()
    } else {
        format!("http://{address}")
    };
    if full.chars().count() > 500 {
        return Err(ApiError::BadRequest("The address is too long".into()));
    }
    let mut parsed = reqwest::Url::parse(&clean_url(&full)?)
        .map_err(|_| ApiError::BadRequest("Enter an address like 10.0.0.5:9100".into()))?;
    if parsed.path() == "/" {
        parsed.set_path("/metrics");
    }
    Ok(parsed.to_string())
}

/// The password, token or key from the form, encrypted.
fn seal_secret(body: &ServiceBody) -> Result<Option<String>, ApiError> {
    let Some(secret) = clean_text(body.auth_secret.clone(), MAX_SECRET_CHARS, "password")? else {
        return Ok(None);
    };
    let sealed = crate::two_factor::encrypt(secret.as_bytes()).map_err(|_| {
        ApiError::BadRequest("Set SECRET_KEY to save a password or token for checks".into())
    })?;
    Ok(Some(sealed))
}

/// How an HTTP check asks: method, headers, body, sign-in, TLS and redirects.
fn clean_request(body: &ServiceBody, clean: &mut CleanService) -> Result<(), ApiError> {
    let method = body.http_method.trim().to_uppercase();
    if !HTTP_METHODS.contains(&method.as_str()) {
        return Err(ApiError::BadRequest(
            "Pick one of the listed methods".into(),
        ));
    }
    clean.http_headers = clean_text(body.http_headers.clone(), MAX_HEADERS_CHARS, "headers")?;
    if let Some(headers) = &clean.http_headers {
        parse_headers(headers).map_err(ApiError::BadRequest)?;
    }
    clean.http_body = clean_text(body.http_body.clone(), MAX_BODY_CHARS, "body")?;
    if clean.http_body.is_some() && (method == "GET" || method == "HEAD") {
        return Err(ApiError::BadRequest(format!(
            "A {method} request has no body. Pick POST, PUT or PATCH, or empty the body."
        )));
    }
    clean.http_method = method;

    clean_sign_in(body, clean)?;

    if !(0..=20).contains(&body.max_redirects) {
        return Err(ApiError::BadRequest(
            "Follow between 0 and 20 redirects".into(),
        ));
    }
    clean.max_redirects = body.max_redirects;
    clean.ignore_tls = body.ignore_tls;

    clean.json_path = clean_text(body.json_path.clone(), 200, "JSON path")?;
    if let Some(path) = &clean.json_path {
        json_pointer(path).map_err(ApiError::BadRequest)?;
        clean.json_expected = clean_text(body.json_expected.clone(), 500, "expected JSON value")?;
    }

    clean.http_proxy = clean_text(body.http_proxy.clone(), 500, "proxy")?;
    if let Some(proxy) = &clean.http_proxy {
        let scheme = reqwest::Url::parse(proxy)
            .map(|url| url.scheme().to_string())
            .unwrap_or_default();
        if !PROXY_SCHEMES.contains(&scheme.as_str()) {
            return Err(ApiError::BadRequest(
                "Enter the proxy as http://, https:// or socks5://, like http://proxy.local:3128"
                    .into(),
            ));
        }
    }

    clean.client_cert = clean_text(
        body.client_cert.clone(),
        MAX_PEM_CHARS,
        "client certificate",
    )?;
    if let Some(cert) = &clean.client_cert {
        if !cert.contains("BEGIN CERTIFICATE") {
            return Err(ApiError::BadRequest(
                "Paste the client certificate in PEM, starting with -----BEGIN CERTIFICATE-----"
                    .into(),
            ));
        }
        if let Some(key) = clean_text(body.client_key.clone(), MAX_PEM_CHARS, "private key")? {
            identity_from_pem(cert, &key).map_err(ApiError::BadRequest)?;
            let sealed = crate::two_factor::encrypt(key.as_bytes()).map_err(|_| {
                ApiError::BadRequest("Set SECRET_KEY to save a private key for checks".into())
            })?;
            clean.client_key = Some(sealed);
        }
    }
    Ok(())
}

fn clean_sign_in(body: &ServiceBody, clean: &mut CleanService) -> Result<(), ApiError> {
    let auth_type = body.auth_type.trim().to_lowercase();
    if !AUTH_TYPES.contains(&auth_type.as_str()) {
        return Err(ApiError::BadRequest(
            "Pick none, Basic or bearer token as the sign-in".into(),
        ));
    }
    if auth_type == "basic" {
        clean.auth_username = clean_text(body.auth_username.clone(), 200, "username")?;
        if clean.auth_username.is_none() {
            return Err(ApiError::BadRequest(
                "Enter the username for Basic sign-in".into(),
            ));
        }
    }
    if auth_type != "none" {
        clean.auth_secret = seal_secret(body)?;
    }
    clean.auth_type = auth_type;
    Ok(())
}

fn clean_websocket_url(url: &str) -> Result<String, ApiError> {
    let url = url.trim();
    let valid = crate::services::checker::websocket_http_url(url)
        .and_then(|http| reqwest::Url::parse(&http).ok())
        .is_some_and(|parsed| parsed.host_str().is_some());
    if !valid {
        return Err(ApiError::BadRequest(
            "Enter a WebSocket address, like wss://example.com/socket".into(),
        ));
    }
    Ok(url.to_string())
}

/// A client certificate needs its key, saved already or with the form.
async fn check_client_key(
    db: &PgPool,
    service: &CleanService,
    id: Option<&str>,
) -> Result<(), ApiError> {
    if service.client_cert.is_none() || service.client_key.is_some() {
        return Ok(());
    }
    let saved = match id {
        Some(id) => sqlx::query_scalar("SELECT client_key IS NOT NULL FROM services WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?
            .unwrap_or(false),
        None => false,
    };
    if saved {
        return Ok(());
    }
    Err(ApiError::BadRequest(
        "Paste the private key of the client certificate".into(),
    ))
}

/// The secret part of a push URL.
pub(super) fn new_push_token() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes[..]);
    hex::encode(bytes)
}

/// When a saved password or token may stay. One that was given for another
/// kind of check is never sent to the new address. $2 is the new type.
const KEEPS_SECRET: &str =
    "(check_type = $2 OR (check_type IN ('http', 'websocket') AND $2 IN ('http', 'websocket')))";

/// A bearer token is needed, so one must be saved already or come with the
/// form.
async fn check_secret(
    db: &PgPool,
    service: &CleanService,
    id: Option<&str>,
) -> Result<(), ApiError> {
    // Without a community the usual one is used, "public".
    let optional = service.check_type == "snmp";
    if service.auth_type != "bearer" || service.auth_secret.is_some() || optional {
        return Ok(());
    }
    let saved = match id {
        Some(id) => {
            let query = format!(
                "SELECT auth_secret IS NOT NULL AND {KEEPS_SECRET} FROM services WHERE id = $1"
            );
            sqlx::query_scalar(sqlx::AssertSqlSafe(query))
                .bind(id)
                .bind(&service.check_type)
                .fetch_optional(db)
                .await?
                .unwrap_or(false)
        }
        None => false,
    };
    if saved {
        return Ok(());
    }
    let text = match service.check_type.as_str() {
        "radius" => "Enter the shared secret",
        "steam" => "Enter the Steam Web API key",
        _ => "Enter the token",
    };
    Err(ApiError::BadRequest(text.into()))
}

fn clean_statuses(statuses: &[i32]) -> Result<Vec<i32>, ApiError> {
    let mut cleaned: Vec<i32> = Vec::new();
    for status in statuses {
        if !(100..=599).contains(status) {
            return Err(ApiError::BadRequest(format!(
                "{status} is not a valid HTTP status code"
            )));
        }
        if !cleaned.contains(status) {
            cleaned.push(*status);
        }
    }
    if cleaned.is_empty() {
        return Err(ApiError::BadRequest(
            "Add at least one expected status code".into(),
        ));
    }
    cleaned.sort();
    Ok(cleaned)
}

fn check_interval(seconds: i32) -> Result<(), ApiError> {
    if !(MIN_INTERVAL..=MAX_INTERVAL).contains(&seconds) {
        return Err(ApiError::BadRequest(format!(
            "Check interval must be between {MIN_INTERVAL} seconds and 24 hours"
        )));
    }
    Ok(())
}

/// Turns a name into a URL-safe id, e.g. "Main Website!" -> "main-website".
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// Picks a free id in `table`, adding -2, -3, … when the slug is taken.
pub(super) async fn unique_id(
    db: &PgPool,
    table: &str,
    name: &str,
    fallback: &str,
) -> Result<String, ApiError> {
    let mut base = slugify(name);
    if base.is_empty() {
        base = fallback.to_string();
    }
    let query = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1)");
    let mut candidate = base.clone();
    let mut counter = 2;
    loop {
        let (taken,): (bool,) = sqlx::query_as(sqlx::AssertSqlSafe(query.clone()))
            .bind(&candidate)
            .fetch_one(db)
            .await?;
        if !taken {
            return Ok(candidate);
        }
        candidate = format!("{base}-{counter}");
        counter += 1;
    }
}

async fn check_docker_host(db: &PgPool, host_id: Option<i64>) -> Result<(), ApiError> {
    let Some(host_id) = host_id else {
        return Ok(());
    };
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM docker_hosts WHERE id = $1)")
            .bind(host_id)
            .fetch_one(db)
            .await?;
    if !exists {
        return Err(ApiError::BadRequest(
            "That Docker host does not exist anymore".into(),
        ));
    }
    Ok(())
}

pub(super) async fn check_group(db: &PgPool, group_id: &Option<String>) -> Result<(), ApiError> {
    if let Some(id) = group_id {
        let (exists,): (bool,) =
            sqlx::query_as("SELECT EXISTS(SELECT 1 FROM groups WHERE id = $1)")
                .bind(id)
                .fetch_one(db)
                .await?;
        if !exists {
            return Err(ApiError::BadRequest("That group doesn't exist".into()));
        }
    }
    Ok(())
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<ServicesResponse>, ApiError> {
    user.require("services.view")?;
    let may_edit = user.has("services.edit");
    let groups: Vec<GroupRow> =
        sqlx::query_as("SELECT id, name, sort_order, notify_together, resend_minutes, show_on_page, open_by_default FROM groups ORDER BY sort_order, name")
            .fetch_all(&state.db)
            .await?;
    let mut services: Vec<ServiceRow> = sqlx::query_as(
        r#"
        SELECT id, name, check_type, url, group_id, expected_status, keyword, keyword_absent, dns_record_type,
               dns_expected, cert_warn_days, cert_expires_at, check_interval_seconds, sort_order, docker_host_id,
               slow_above_ms, http_method, http_headers, http_body, auth_type, auth_username,
               auth_secret IS NOT NULL AS has_auth_secret, ignore_tls, timeout_seconds, max_redirects,
               upside_down, down_after_checks, retry_interval_seconds, paused_at, json_path,
               json_expected, http_proxy, client_cert, client_key IS NOT NULL AS has_client_key,
               use_tls, probe_query, cpu_limit, memory_limit, disk_limit, temperature_limit, extra_exporters, public_figures,
               ARRAY(SELECT message FROM server_warnings w WHERE w.service_id = services.id AND w.ended_at IS NULL ORDER BY w.started_at) AS server_warnings,
               push_token, last_push_at, notify_channels, resend_minutes, description, public_link,
               show_on_page,
               ARRAY(SELECT page_id FROM status_page_services sp WHERE sp.service_id = services.id ORDER BY page_id) AS page_ids
        FROM services ORDER BY sort_order, name
        "#,
    )
    .fetch_all(&state.db)
    .await?;
    if !may_edit {
        for service in &mut services {
            service.http_headers = None;
            service.http_proxy = None;
            service.extra_exporters = None;
            service.push_token = None;
        }
    }
    let pages: Vec<PageChoice> =
        sqlx::query_as("SELECT id, name FROM status_pages ORDER BY name, id")
            .fetch_all(&state.db)
            .await?;
    Ok(Json(ServicesResponse {
        groups,
        services,
        pages,
    }))
}

pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<ServiceBody>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    user.require("services.create")?;
    let group_id = body.group_id.clone();
    let interval = body.check_interval_seconds;
    let page_ids = body.page_ids.clone();
    let service = clean_service(body)?;
    check_group(&state.db, &group_id).await?;
    check_docker_host(&state.db, service.docker_host_id).await?;
    check_secret(&state.db, &service, None).await?;
    check_client_key(&state.db, &service, None).await?;
    let name = service.name.clone();

    let id = unique_id(&state.db, "services", &name, "service").await?;
    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO services (id, name, check_type, url, group_id, expected_status, keyword, keyword_absent,
            dns_record_type, dns_expected, cert_warn_days, check_interval_seconds, docker_host_id,
            slow_above_ms, http_method, http_headers, http_body, auth_type, auth_username, auth_secret,
            ignore_tls, timeout_seconds, max_redirects, upside_down, down_after_checks,
            retry_interval_seconds, json_path, json_expected, http_proxy, client_cert, client_key,
            notify_channels, resend_minutes, description, public_link, show_on_page,
            use_tls, probe_query, cpu_limit, memory_limit, disk_limit, temperature_limit,
            extra_exporters, public_figures, push_token, push_started_at, sort_order)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19,
            $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $33, $34, $35, $36, $37,
            $38, $39, $40, $41, $42, $43, $44, $45,
            CASE WHEN $3 IN ('push', 'alert') THEN $32 END, CASE WHEN $3 = 'push' THEN now() END,
            (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM services WHERE group_id IS NOT DISTINCT FROM $5))
        "#,
    )
    .bind(&id)
    .bind(&service.name)
    .bind(&service.check_type)
    .bind(&service.url)
    .bind(&group_id)
    .bind(&service.expected_status)
    .bind(&service.keyword)
    .bind(service.keyword_absent)
    .bind(&service.dns_record_type)
    .bind(&service.dns_expected)
    .bind(service.cert_warn_days)
    .bind(interval)
    .bind(service.docker_host_id)
    .bind(service.slow_above_ms)
    .bind(&service.http_method)
    .bind(&service.http_headers)
    .bind(&service.http_body)
    .bind(&service.auth_type)
    .bind(&service.auth_username)
    .bind(&service.auth_secret)
    .bind(service.ignore_tls)
    .bind(service.timeout_seconds)
    .bind(service.max_redirects)
    .bind(service.upside_down)
    .bind(service.down_after_checks)
    .bind(service.retry_interval_seconds)
    .bind(&service.json_path)
    .bind(&service.json_expected)
    .bind(&service.http_proxy)
    .bind(&service.client_cert)
    .bind(&service.client_key)
    .bind(new_push_token())
    .bind(&service.notify_channels)
    .bind(service.resend_minutes)
    .bind(&service.description)
    .bind(&service.public_link)
    .bind(service.show_on_page)
    .bind(service.use_tls)
    .bind(&service.probe_query)
    .bind(service.cpu_limit)
    .bind(service.memory_limit)
    .bind(service.disk_limit)
    .bind(service.temperature_limit)
    .bind(&service.extra_exporters)
    .bind(&service.public_figures)
    .execute(&mut *tx)
    .await?;
    set_pages(&mut tx, &id, page_ids).await?;
    tx.commit().await?;
    crate::services::scheduler::wake();

    let details = activity::created(activity::snapshot(&state.db, "services", &id).await);
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "added service",
        Some(id.clone()),
        &name,
        details,
    )
    .await;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// Puts a service on these extra status pages and takes it off the others.
async fn set_pages(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    pages: Option<Vec<i64>>,
) -> Result<(), ApiError> {
    let Some(pages) = pages else {
        return Ok(());
    };
    sqlx::query("DELETE FROM status_page_services WHERE service_id = $1 AND page_id <> ALL($2)")
        .bind(id)
        .bind(&pages)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO status_page_services (page_id, service_id) SELECT id, $1 FROM status_pages WHERE id = ANY($2) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&pages)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn page_names(db: &sqlx::PgPool, id: &str) -> Result<Vec<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT p.name FROM status_pages p JOIN status_page_services sp ON sp.page_id = p.id WHERE sp.service_id = $1 ORDER BY p.name",
    )
    .bind(id)
    .fetch_all(db)
    .await?)
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(body): Json<ServiceBody>,
) -> Result<StatusCode, ApiError> {
    user.require("services.edit")?;
    let group_id = body.group_id.clone();
    let interval = body.check_interval_seconds;
    let page_ids = body.page_ids.clone();
    let service = clean_service(body)?;
    check_group(&state.db, &group_id).await?;
    check_docker_host(&state.db, service.docker_host_id).await?;
    check_secret(&state.db, &service, Some(&id)).await?;
    check_client_key(&state.db, &service, Some(&id)).await?;
    let name = service.name.clone();
    let before = activity::snapshot(&state.db, "services", &id).await;
    let pages_before = page_names(&state.db, &id).await?;

    // A new address or type means the stored certificate date may be wrong,
    // so it is read again on the next check.
    let mut tx = state.db.begin().await?;
    let query = format!(
        r#"
        UPDATE services
        SET name = $1, check_type = $2, url = $3, group_id = $4, expected_status = $5, keyword = $6,
            keyword_absent = $7, dns_record_type = $8, dns_expected = $9, cert_warn_days = $10,
            check_interval_seconds = $11, docker_host_id = $13, slow_above_ms = $14,
            http_method = $15, http_headers = $16, http_body = $17, auth_type = $18, auth_username = $19,
            auth_secret = CASE WHEN $18 = 'none' THEN NULL ELSE COALESCE($20, CASE WHEN {KEEPS_SECRET} THEN auth_secret END) END,
            ignore_tls = $21, timeout_seconds = $22, max_redirects = $23, upside_down = $24,
            down_after_checks = $25, retry_interval_seconds = $26,
            json_path = $27, json_expected = $28, http_proxy = $29, client_cert = $30,
            client_key = CASE WHEN $30 IS NULL THEN NULL ELSE COALESCE($31, client_key) END,
            push_token = CASE WHEN $2 IN ('push', 'alert') THEN COALESCE(push_token, $32) ELSE push_token END,
            notify_channels = $33, resend_minutes = $34,
            description = $35, public_link = $36, show_on_page = $37,
            use_tls = $38, probe_query = $39,
            cpu_limit = $40, memory_limit = $41, disk_limit = $42, temperature_limit = $43,
            extra_exporters = $44, public_figures = $45,
            push_started_at = CASE WHEN $2 <> 'push' THEN NULL
                WHEN check_type <> 'push' OR check_interval_seconds <> $11 THEN now()
                ELSE push_started_at END,
            slow_since = CASE WHEN slow_above_ms IS NOT DISTINCT FROM $14 THEN slow_since END,
            slow_ms = CASE WHEN slow_above_ms IS NOT DISTINCT FROM $14 THEN slow_ms END,
            slow_limit_ms = CASE WHEN slow_above_ms IS NOT DISTINCT FROM $14 THEN slow_limit_ms END,
            next_check_at = now(),
            cert_checked_at = CASE WHEN url = $3 AND check_type = $2 THEN cert_checked_at END,
            cert_expires_at = CASE WHEN url = $3 AND check_type = $2 THEN cert_expires_at END,
            cert_warned_for = CASE WHEN url = $3 AND check_type = $2 THEN cert_warned_for END
        WHERE id = $12
        "#
    );
    let moved: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM services WHERE id = $1 AND url <> $2)")
            .bind(&id)
            .bind(&service.url)
            .fetch_one(&mut *tx)
            .await?;
    let updated = sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(&service.name)
        .bind(&service.check_type)
        .bind(&service.url)
        .bind(&group_id)
        .bind(&service.expected_status)
        .bind(&service.keyword)
        .bind(service.keyword_absent)
        .bind(&service.dns_record_type)
        .bind(&service.dns_expected)
        .bind(service.cert_warn_days)
        .bind(interval)
        .bind(&id)
        .bind(service.docker_host_id)
        .bind(service.slow_above_ms)
        .bind(&service.http_method)
        .bind(&service.http_headers)
        .bind(&service.http_body)
        .bind(&service.auth_type)
        .bind(&service.auth_username)
        .bind(&service.auth_secret)
        .bind(service.ignore_tls)
        .bind(service.timeout_seconds)
        .bind(service.max_redirects)
        .bind(service.upside_down)
        .bind(service.down_after_checks)
        .bind(service.retry_interval_seconds)
        .bind(&service.json_path)
        .bind(&service.json_expected)
        .bind(&service.http_proxy)
        .bind(&service.client_cert)
        .bind(&service.client_key)
        .bind(new_push_token())
        .bind(&service.notify_channels)
        .bind(service.resend_minutes)
        .bind(&service.description)
        .bind(&service.public_link)
        .bind(service.show_on_page)
        .bind(service.use_tls)
        .bind(&service.probe_query)
        .bind(service.cpu_limit)
        .bind(service.memory_limit)
        .bind(service.disk_limit)
        .bind(service.temperature_limit)
        .bind(&service.extra_exporters)
        .bind(&service.public_figures)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(ApiError::NotFound);
    }
    if service.check_type != "server" || moved {
        crate::services::server_stats::start_over(&mut tx, &id).await?;
    }
    set_pages(&mut tx, &id, page_ids).await?;
    tx.commit().await?;
    crate::services::scheduler::wake();

    let mut details =
        activity::changes(before, activity::snapshot(&state.db, "services", &id).await);
    let pages_after = page_names(&state.db, &id).await?;
    if pages_before != pages_after {
        let all = details.get_or_insert_with(|| serde_json::json!({ "changes": {} }));
        all["changes"]["status_pages"] =
            serde_json::json!({ "from": pages_before, "to": pages_after });
    }
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "edited service",
        Some(id),
        &name,
        details,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    user.require("services.delete")?;
    remove(&state, &user, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a service and takes it out of incidents and maintenance.
pub(super) async fn remove(state: &AppState, user: &CurrentUser, id: &str) -> Result<(), ApiError> {
    let before = activity::snapshot(&state.db, "services", id).await;
    let mut tx = state.db.begin().await?;
    let on_main: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM services s WHERE s.id = $1 AND {})",
        crate::subscribers::ON_PAGE
    )))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let deleted: Option<(String,)> =
        sqlx::query_as("DELETE FROM services WHERE id = $1 RETURNING name")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (name,) = deleted.ok_or(ApiError::NotFound)?;
    let id = id.to_string();
    sqlx::query("UPDATE incidents SET affected_services = array_remove(affected_services, $1), off_main_page = off_main_page OR (NOT $2 AND cardinality(array_remove(affected_services, $1)) = 0) WHERE $1 = ANY(affected_services)")
        .bind(&id)
        .bind(on_main)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE maintenance SET affected_services = array_remove(affected_services, $1), off_main_page = off_main_page OR (NOT $2 AND cardinality(array_remove(affected_services, $1)) = 0) WHERE $1 = ANY(affected_services)")
        .bind(&id)
        .bind(on_main)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE incident_updates SET affected_services = array_remove(affected_services, $1) WHERE $1 = ANY(affected_services)")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE maintenance_updates SET affected_services = array_remove(affected_services, $1) WHERE $1 = ANY(affected_services)")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if let Err(e) = crate::db::delete_daily_statuses(&state.redis, &id).await {
        tracing::warn!("Could not clear the cached days of {id}: {e}");
    }

    activity::record(
        &state.db,
        user,
        PERMISSION,
        "deleted service",
        None,
        &name,
        activity::deleted(before),
    )
    .await;
    Ok(())
}

#[derive(Deserialize)]
pub struct PauseBody {
    paused: bool,
}

/// Pausing stops checks and alerts. The status page shows the service as
/// paused, and the paused time doesn't count in its uptime.
pub async fn pause(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(body): Json<PauseBody>,
) -> Result<StatusCode, ApiError> {
    user.require("services.edit")?;
    set_paused(&state, &user, &id, body.paused).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn set_paused(
    state: &AppState,
    user: &CurrentUser,
    id: &str,
    paused: bool,
) -> Result<(), ApiError> {
    let changed: Option<(String,)> = if paused {
        sqlx::query_as(
            "UPDATE services SET paused_at = now() WHERE id = $1 AND paused_at IS NULL RETURNING name",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?
    } else {
        sqlx::query_as(
            "UPDATE services SET paused_at = NULL, next_check_at = now(), push_started_at = CASE WHEN check_type = 'push' THEN now() END WHERE id = $1 AND paused_at IS NOT NULL RETURNING name",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?
    };
    let Some((name,)) = changed else {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM services WHERE id = $1)")
                .bind(id)
                .fetch_one(&state.db)
                .await?;
        if exists {
            return Ok(());
        }
        return Err(ApiError::NotFound);
    };
    let action = if paused {
        crate::notifications::after_pause(&state.db, id).await;
        "paused service"
    } else {
        crate::services::scheduler::wake();
        "resumed service"
    };
    activity::record(
        &state.db,
        user,
        PERMISSION,
        action,
        Some(id.to_string()),
        &name,
        None,
    )
    .await;
    Ok(())
}

#[derive(Serialize)]
pub struct TestResult {
    /// Saved as a check, so it shows in the check log.
    saved: bool,
    status: String,
    response_time: i32,
    status_code: Option<i32>,
    error: Option<String>,
    details: Option<String>,
}

/// Runs the check of one service right away and shows the whole result. It
/// is saved like any other check, so it shows in the check log and counts for
/// down, up and slow. A paused service is only tested, not saved.
pub async fn test_now(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<Json<TestResult>, ApiError> {
    user.require("services.check")?;
    let query = format!("SELECT {CHECK_COLUMNS} FROM services WHERE id = $1");
    let service: Option<CheckableService> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(&id)
        .fetch_optional(&state.db)
        .await?;
    let Some(service) = service else {
        return Err(ApiError::NotFound);
    };
    if service.check_type == "push" {
        return Err(ApiError::BadRequest(
            "A heartbeat check waits for your service to call its push URL, so there is nothing to test from here.".into(),
        ));
    }
    if service.check_type == "alert" {
        return Err(ApiError::BadRequest(
            "An alert webhook waits for alerts sent to its URL, so there is nothing to test from here.".into(),
        ));
    }
    if let Some(wait) =
        cooldown_wait(&state, &format!("test-now:{id}"), TEST_NOW_COOLDOWN_SECONDS).await
    {
        return Err(ApiError::TooManyRequests(format!(
            "This service was just tested. Try again in {wait} seconds."
        )));
    }
    let client =
        crate::services::address_guard::http_client(crate::services::scheduler::USER_AGENT)
            .map_err(|e| ApiError::Internal(e.into()))?;
    let Some(result) = check_service(&client, &service).await else {
        return Ok(Json(TestResult {
            status: "starting".into(),
            response_time: 0,
            status_code: None,
            error: Some(
                "The container is still starting; its health check has no answer yet.".into(),
            ),
            details: None,
            saved: false,
        }));
    };
    let paused: bool =
        sqlx::query_scalar("SELECT paused_at IS NOT NULL FROM services WHERE id = $1")
            .bind(&id)
            .fetch_optional(&state.db)
            .await?
            .unwrap_or(true);
    if !paused {
        crate::db::record(&state.db, &result)
            .await
            .map_err(ApiError::Internal)?;
        crate::notifications::after_check(&state.db, &id).await;
        crate::services::slow_checker::after_check(&state.db, &id).await;
        crate::services::server_stats::after_check(&state.db, &result).await;
    }
    Ok(Json(TestResult {
        saved: !paused,
        status: result.status,
        response_time: result.response_time_ms,
        status_code: result.status_code,
        error: result.error,
        details: result.details,
    }))
}

/// How often "Check all now" may run, for everyone together.
const CHECK_ALL_COOLDOWN_SECONDS: i64 = 30;

/// How often one service may be tested with "Test now".
const TEST_NOW_COOLDOWN_SECONDS: i64 = 10;

/// Seconds left before the action behind `key` may run again, or None when it
/// may run now (and the cooldown starts). If Redis is down it keeps working.
async fn cooldown_wait(state: &AppState, key: &str, seconds: i64) -> Option<i64> {
    let result: anyhow::Result<Option<i64>> = async {
        let mut conn = state.redis.get().await?;
        let set: Option<String> = deadpool_redis::redis::cmd("SET")
            .arg(key)
            .arg("1")
            .arg("NX")
            .arg("EX")
            .arg(seconds)
            .query_async(&mut conn)
            .await?;
        if set.is_some() {
            return Ok(None);
        }
        let ttl: i64 = deadpool_redis::redis::cmd("TTL")
            .arg(key)
            .query_async(&mut conn)
            .await?;
        Ok(Some(ttl.max(1)))
    }
    .await;
    result.unwrap_or_else(|e| {
        tracing::warn!("Could not read the cooldown {key}: {e}");
        None
    })
}

pub async fn check_now(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<StatusCode, ApiError> {
    user.require("services.check")?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services")
        .fetch_one(&state.db)
        .await?;
    if count == 0 {
        return Err(ApiError::BadRequest(
            "There are no services to check yet.".into(),
        ));
    }
    if let Some(wait) =
        cooldown_wait(&state, "check-all:cooldown", CHECK_ALL_COOLDOWN_SECONDS).await
    {
        return Err(ApiError::TooManyRequests(format!(
            "All services were just checked. Try again in {wait} seconds."
        )));
    }
    let result = sqlx::query("UPDATE services SET next_check_at = now() WHERE paused_at IS NULL")
        .execute(&state.db)
        .await?;
    crate::services::scheduler::wake();
    let details = serde_json::json!({ "services": result.rows_affected() });
    activity::record(
        &state.db,
        &user,
        PERMISSION,
        "checked all services now",
        None,
        "",
        Some(details),
    )
    .await;
    Ok(StatusCode::ACCEPTED)
}

pub async fn create_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<GroupBody>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    user.require("groups.create")?;
    let name = clean_name(&body.name)?;
    let id = unique_id(&state.db, "groups", &name, "group").await?;

    sqlx::query(
        "INSERT INTO groups (id, name, sort_order) VALUES ($1, $2, (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM groups))",
    )
    .bind(&id)
    .bind(&name)
    .execute(&state.db)
    .await?;

    let details = activity::created(activity::snapshot(&state.db, "groups", &id).await);
    activity::record(
        &state.db,
        &user,
        "groups",
        "added group",
        None,
        &name,
        details,
    )
    .await;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

pub async fn update_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(body): Json<GroupBody>,
) -> Result<StatusCode, ApiError> {
    user.require("groups.edit")?;
    let name = clean_name(&body.name)?;
    let resend = body.resend_minutes.filter(|minutes| *minutes > 0);
    if resend.is_some_and(|minutes| minutes > 1440) {
        return Err(ApiError::BadRequest(
            "Resend can be at most every 1440 minutes (a day).".into(),
        ));
    }
    let before = activity::snapshot(&state.db, "groups", &id).await;
    let updated = match body.notify_together {
        // Turning it off forgets the group's down state, so turning it on
        // later starts fresh.
        Some(together) => sqlx::query(
            r#"
            UPDATE groups SET name = $1, notify_together = $3, resend_minutes = $4,
                down_since = CASE WHEN $3 THEN down_since END,
                last_notified_at = CASE WHEN $3 THEN last_notified_at END
            WHERE id = $2
            "#,
        )
        .bind(&name)
        .bind(&id)
        .bind(together)
        .bind(resend),
        None => sqlx::query("UPDATE groups SET name = $1 WHERE id = $2")
            .bind(&name)
            .bind(&id),
    }
    .execute(&state.db)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::NotFound);
    }
    if body.show_on_page.is_some() || body.open_by_default.is_some() {
        sqlx::query(
            "UPDATE groups SET show_on_page = COALESCE($2, show_on_page), open_by_default = COALESCE($3, open_by_default) WHERE id = $1",
        )
        .bind(&id)
        .bind(body.show_on_page)
        .bind(body.open_by_default)
        .execute(&state.db)
        .await?;
    }
    let details = activity::changes(before, activity::snapshot(&state.db, "groups", &id).await);
    activity::record(
        &state.db,
        &user,
        "groups",
        "edited group",
        None,
        &name,
        details,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Services in the group are kept; they move to "Other" (group_id becomes NULL).
pub async fn delete_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    user.require("groups.delete")?;
    let before = activity::snapshot(&state.db, "groups", &id).await;
    let deleted: Option<(String,)> =
        sqlx::query_as("DELETE FROM groups WHERE id = $1 RETURNING name")
            .bind(&id)
            .fetch_optional(&state.db)
            .await?;
    let (name,) = deleted.ok_or(ApiError::NotFound)?;
    // Its services move to Other, so subscribers who picked it follow them.
    sqlx::query(
        "UPDATE subscribers SET group_ids = array_append(array_remove(array_remove(group_ids, $1), $2), $2) WHERE $1 = ANY(group_ids)",
    )
    .bind(&id)
    .bind(crate::subscribers::OTHER)
    .execute(&state.db)
    .await?;
    activity::record(
        &state.db,
        &user,
        "groups",
        "deleted group",
        None,
        &name,
        activity::deleted(before),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Rewrites sort_order as 0, 1, 2, … in the given order.
pub(super) async fn save_order(db: &PgPool, table: &str, ids: Vec<String>) -> Result<(), ApiError> {
    let query = format!(
        "UPDATE {table} t SET sort_order = o.position - 1 FROM unnest($1::text[]) WITH ORDINALITY AS o(id, position) WHERE t.id = o.id"
    );
    sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(&ids)
        .execute(db)
        .await?;
    Ok(())
}
