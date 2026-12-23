use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use hickory_resolver::proto::rr::{RData, RecordType};
use hickory_resolver::TokioResolver;
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::models::CheckResult;

/// How long reading a certificate may take. Checks have their own timeout.
const CERTIFICATE_TIMEOUT: Duration = Duration::from_secs(10);
/// A keyword is only searched in the first part of a page, so a huge
/// download can't tie up the checker.
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// How much of a failed answer is kept for the check log.
const DETAIL_BODY_BYTES: usize = 2 * 1024;
/// Headers worth seeing when a check fails.
const DETAIL_HEADERS: [&str; 6] = [
    "content-type",
    "content-length",
    "server",
    "location",
    "retry-after",
    "cf-ray",
];

pub const CHECK_TYPES: [&str; 27] = [
    "http",
    "tcp",
    "dns",
    "ping",
    "docker",
    "postgres",
    "mysql",
    "redis",
    "minecraft",
    "bedrock",
    "source",
    "smtp",
    "imap",
    "pop3",
    "push",
    "websocket",
    "alert",
    "browser",
    "snmp",
    "radius",
    "steam",
    "mqtt",
    "kafka",
    "grpc",
    "sqlserver",
    "mongodb",
    "server",
];
pub const DNS_RECORD_TYPES: [&str; 5] = ["A", "AAAA", "CNAME", "MX", "TXT"];
pub const HTTP_METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
pub const AUTH_TYPES: [&str; 3] = ["none", "basic", "bearer"];

/// The columns a `CheckableService` is read from, for every query that loads
/// one, so the scheduler and "Test now" check exactly the same way.
pub const CHECK_COLUMNS: &str = "id, check_type, url, expected_status, keyword, keyword_absent, \
    dns_record_type, dns_expected, cert_warn_days, cert_checked_at, http_method, http_headers, \
    http_body, auth_type, auth_username, auth_secret, ignore_tls, timeout_seconds, max_redirects, \
    upside_down, down_after_checks, retry_interval_seconds, check_interval_seconds, json_path, \
    json_expected, http_proxy, client_cert, client_key, use_tls, probe_query, extra_exporters, \
    GREATEST(last_push_at, push_started_at) AS push_base, \
    (SELECT address FROM docker_hosts WHERE docker_hosts.id = services.docker_host_id) AS docker_address";

/// A service as read from the database
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CheckableService {
    pub id: String,
    pub check_type: String,
    pub url: String,
    pub expected_status: Vec<i32>,
    pub keyword: Option<String>,
    pub keyword_absent: bool,
    pub dns_record_type: Option<String>,
    pub dns_expected: Option<String>,
    pub cert_warn_days: Option<i32>,
    pub cert_checked_at: Option<DateTime<Utc>>,
    pub http_method: String,
    /// One header per line, as "Name: value".
    pub http_headers: Option<String>,
    pub http_body: Option<String>,
    pub auth_type: String,
    pub auth_username: Option<String>,
    /// The password or token, encrypted with SECRET_KEY.
    pub auth_secret: Option<String>,
    pub ignore_tls: bool,
    pub timeout_seconds: i32,
    pub max_redirects: i32,
    /// Down when it answers, up when it doesn't.
    pub upside_down: bool,
    /// Failed checks in a row before it counts as down. None means the site
    /// setting.
    pub down_after_checks: Option<i32>,
    /// How soon to check again after a failed check, until it counts as down.
    pub retry_interval_seconds: Option<i32>,
    pub check_interval_seconds: i32,
    /// Like data.status, a value in the JSON answer that must match.
    pub json_path: Option<String>,
    /// What the value must be. Empty means it only has to be there.
    pub json_expected: Option<String>,
    pub http_proxy: Option<String>,
    /// A client certificate for mTLS, in PEM.
    pub client_cert: Option<String>,
    /// Its private key, encrypted with SECRET_KEY.
    pub client_key: Option<String>,
    /// TLS from the start, for brokers, databases and gRPC.
    pub use_tls: bool,
    /// What to ask for: an SNMP OID, an MQTT topic or a gRPC service name.
    pub probe_query: Option<String>,
    /// More exporter addresses of a server, one per line.
    pub extra_exporters: Option<String>,
    /// The last heartbeat, or when waiting for one started.
    pub push_base: Option<DateTime<Utc>>,
    /// The address of the chosen Docker host; None means the default one.
    pub docker_address: Option<String>,
}

impl CheckableService {
    fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_seconds.clamp(1, 60) as u64)
    }
}

/// Performs a single check against one service and returns the result. None
/// when there is no answer yet, like a container that is still starting.
pub async fn check_service(
    client: &reqwest::Client,
    service: &CheckableService,
) -> Option<CheckResult> {
    // Waiting for the browser is not part of the response time.
    let _turn = match service.check_type.as_str() {
        "browser" => super::browser::turn().await,
        _ => None,
    };
    let start = Instant::now();
    let timeout = service.timeout();
    let mut server = None;
    let outcome = match service.check_type.as_str() {
        "tcp" => check_tcp(&service.url, timeout).await,
        "dns" => check_dns(service).await,
        "http" => check_http(client, service).await,
        "websocket" => check_websocket(service).await,
        "alert" => return None,
        "server" => super::exporters::read(client, service, timeout)
            .await
            .map(|reading| {
                server = Some(Box::new(reading));
                None
            }),
        "push" => match push_deadline(service) {
            Some(deadline) if deadline > Utc::now() => return None,
            _ => Err(failed(format!(
                "No heartbeat arrived in the last {}.",
                duration_text(service.check_interval_seconds)
            ))),
        },
        "docker" => {
            let address = service
                .docker_address
                .clone()
                .unwrap_or_else(crate::docker::default_address);
            match crate::docker::container_status(&address, &service.url).await {
                Ok(true) => Ok(None),
                Ok(false) => return None,
                Err(reason) => Err(failed(reason)),
            }
        }
        "browser" => super::browser::run(service, timeout)
            .await
            .map(|_| None)
            .map_err(failed),
        other if super::protocols::handles(other) => match auth_secret(service) {
            Ok(secret) => super::protocols::run(client, service, &secret, timeout)
                .await
                .map(|_| None)
                .map_err(failed),
            Err(failure) => Err(failure),
        },
        other => super::probes::run(other, &service.url, timeout)
            .await
            .map(|_| None)
            .map_err(failed),
    };
    let response_time_ms = start.elapsed().as_millis() as i32;
    let outcome = if service.upside_down {
        upside_down(outcome)
    } else {
        outcome
    };

    let (status, status_code, error, details) = match outcome {
        Ok(code) => ("online", code, None, None),
        Err(failure) => (
            "offline",
            failure.status_code,
            Some(failure.reason),
            failure.details,
        ),
    };
    Some(CheckResult {
        service_id: service.id.clone(),
        status: status.into(),
        response_time_ms,
        status_code,
        error,
        details,
        server,
    })
}

pub(super) struct Failure {
    status_code: Option<i32>,
    pub(super) reason: String,
    details: Option<String>,
}

pub(super) fn failed(reason: impl Into<String>) -> Failure {
    Failure {
        status_code: None,
        reason: reason.into(),
        details: None,
    }
}

/// For a service that should not answer, like a port that must stay closed.
fn upside_down(outcome: Result<Option<i32>, Failure>) -> Result<Option<i32>, Failure> {
    match outcome {
        Ok(code) => Err(Failure {
            status_code: code,
            reason: "It answered, and this check is upside down.".into(),
            details: None,
        }),
        Err(failure) => Ok(failure.status_code),
    }
}

/// Headers from the service form: one per line, as "Name: value".
pub fn parse_headers(text: &str) -> Result<reqwest::header::HeaderMap, String> {
    use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
    let mut headers = HeaderMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            let shown: String = line.chars().take(40).collect();
            return Err(format!(
                "Write each header as Name: value. \"{shown}\" has no colon."
            ));
        };
        let name = HeaderName::from_bytes(name.trim().as_bytes())
            .map_err(|_| format!("\"{}\" is not a valid header name.", name.trim()))?;
        let value = HeaderValue::from_str(value.trim())
            .map_err(|_| format!("The value of the {name} header is not valid."))?;
        headers.append(name, value);
    }
    Ok(headers)
}

/// A body that starts like JSON and parses as JSON is sent as JSON, unless
/// the headers already say what it is.
fn looks_like_json(body: &str) -> bool {
    let trimmed = body.trim_start();
    (trimmed.starts_with('{') || trimmed.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(body).is_ok()
}

/// The saved password or token, decrypted.
fn auth_secret(service: &CheckableService) -> Result<String, Failure> {
    let Some(sealed) = service.auth_secret.as_deref() else {
        return Ok(String::new());
    };
    let plain = crate::two_factor::decrypt(sealed).map_err(|_| {
        failed("The saved password or token could not be read. Was SECRET_KEY changed? Enter it again.")
    })?;
    Ok(String::from_utf8_lossy(&plain).into_owned())
}

/// The status line, the useful headers and the start of the body.
fn answer_details(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    body: &str,
) -> String {
    let mut text = format!("HTTP {}\n", status);
    for name in DETAIL_HEADERS {
        if let Some(value) = headers.get(name).and_then(|value| value.to_str().ok()) {
            text.push_str(&format!("{name}: {value}\n"));
        }
    }
    let mut excerpt: String = body.chars().take(DETAIL_BODY_BYTES).collect();
    if body.len() > excerpt.len() {
        excerpt.push_str("\n…");
    }
    if !excerpt.trim().is_empty() {
        text.push('\n');
        text.push_str(excerpt.trim());
    }
    text
}

/// Every layer of a request error, for the check log.
fn error_chain(error: &reqwest::Error) -> String {
    let mut parts = vec![error.to_string()];
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        parts.push(inner.to_string());
        source = inner.source();
    }
    parts.join("\ncaused by: ")
}

/// Status code on success. Fails on another code, no answer, or a keyword
/// that is missing (or present when it must not be).
async fn check_http(
    client: &reqwest::Client,
    service: &CheckableService,
) -> Result<Option<i32>, Failure> {
    if let Err(message) = crate::services::address_guard::check_url(&service.url) {
        return Err(Failure {
            status_code: None,
            reason: message,
            details: None,
        });
    }
    let timeout = service.timeout();
    let own_client;
    let client = if service.ignore_tls
        || service.max_redirects as usize != crate::services::address_guard::DEFAULT_REDIRECTS
        || service.http_proxy.is_some()
        || service.client_cert.is_some()
    {
        own_client = own_client_for(service, false)?;
        &own_client
    } else {
        client
    };
    let method =
        reqwest::Method::from_bytes(service.http_method.as_bytes()).unwrap_or(reqwest::Method::GET);
    let request = build_request(client, service, method, &service.url)?;
    let response = request.send().await.map_err(|e| Failure {
        status_code: None,
        reason: http_error(&e, timeout),
        details: Some(error_chain(&e)),
    })?;
    let status = response.status();
    let headers = response.headers().clone();
    let code = status.as_u16() as i32;
    if !service.expected_status.contains(&code) {
        let body = read_body(response, timeout).await.unwrap_or_default();
        return Err(Failure {
            status_code: Some(code),
            reason: format!("It answered with status {code}."),
            details: Some(answer_details(status, &headers, &body)),
        });
    }

    let keyword = service.keyword.as_deref().filter(|word| !word.is_empty());
    let json_path = service.json_path.as_deref().filter(|path| !path.is_empty());
    if keyword.is_none() && json_path.is_none() {
        return Ok(Some(code));
    }
    let body = read_body(response, timeout).await.map_err(|e| Failure {
        status_code: Some(code),
        reason: "The answer could not be read.".into(),
        details: Some(e.to_string()),
    })?;
    if let Some(path) = json_path {
        let expected = service.json_expected.as_deref().unwrap_or("");
        if let Err(reason) = check_json(&body, path, expected) {
            return Err(Failure {
                status_code: Some(code),
                reason,
                details: Some(answer_details(status, &headers, &body)),
            });
        }
    }
    let Some(keyword) = keyword else {
        return Ok(Some(code));
    };
    let found = body.to_lowercase().contains(&keyword.to_lowercase());
    if found && service.keyword_absent {
        return Err(Failure {
            status_code: Some(code),
            reason: format!("The page contains \"{keyword}\"."),
            details: Some(answer_details(status, &headers, &body)),
        });
    }
    if !found && !service.keyword_absent {
        return Err(Failure {
            status_code: Some(code),
            reason: format!("The page does not contain \"{keyword}\"."),
            details: Some(answer_details(status, &headers, &body)),
        });
    }
    Ok(Some(code))
}

/// The request of an HTTP or WebSocket check: headers, body and sign-in.
fn build_request(
    client: &reqwest::Client,
    service: &CheckableService,
    method: reqwest::Method,
    url: &str,
) -> Result<reqwest::RequestBuilder, Failure> {
    let headers = parse_headers(service.http_headers.as_deref().unwrap_or("")).map_err(failed)?;
    let has_type = headers.contains_key(reqwest::header::CONTENT_TYPE);
    let mut request = client
        .request(method, url)
        .timeout(service.timeout())
        .headers(headers);
    if let Some(body) = service.http_body.as_deref().filter(|body| !body.is_empty()) {
        if !has_type && looks_like_json(body) {
            request = request.header(reqwest::header::CONTENT_TYPE, "application/json");
        }
        request = request.body(body.to_string());
    }
    if service.auth_type == "basic" {
        let username = service.auth_username.clone().unwrap_or_default();
        request = request.basic_auth(username, Some(auth_secret(service)?));
    } else if service.auth_type == "bearer" {
        request = request.bearer_auth(auth_secret(service)?);
    }
    Ok(request)
}

/// A client with the service's own TLS, redirect, proxy and certificate
/// choices.
fn own_client_for(
    service: &CheckableService,
    http1_only: bool,
) -> Result<reqwest::Client, Failure> {
    let identity = match &service.client_cert {
        Some(cert) => Some(client_identity(cert, service.client_key.as_deref())?),
        None => None,
    };
    let options = crate::services::address_guard::ClientOptions {
        ignore_tls: service.ignore_tls,
        max_redirects: service.max_redirects.clamp(0, 20) as usize,
        proxy: service.http_proxy.clone(),
        identity,
        http1_only,
    };
    crate::services::address_guard::http_client_with(
        crate::services::scheduler::USER_AGENT,
        options,
    )
    .map_err(|e| failed(format!("The HTTP client could not be set up: {e}.")))
}

/// The certificate and its decrypted key, ready for the client.
fn client_identity(cert: &str, sealed_key: Option<&str>) -> Result<reqwest::Identity, Failure> {
    let Some(sealed) = sealed_key else {
        return Err(failed(
            "The client certificate has no private key. Paste it again.",
        ));
    };
    let key = crate::two_factor::decrypt(sealed)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| {
            failed("The private key of the client certificate could not be read. Was SECRET_KEY changed? Paste it again.")
        })?;
    identity_from_pem(cert, &key).map_err(failed)
}

/// Joins a PEM certificate and key into a client identity.
pub fn identity_from_pem(cert: &str, key: &str) -> Result<reqwest::Identity, String> {
    let pem = format!("{}\n{}\n", cert.trim(), key.trim());
    reqwest::Identity::from_pem(pem.as_bytes())
        .map_err(|_| "The client certificate or its key is not valid PEM.".to_string())
}

/// When a heartbeat check counts as missed: one interval after the last
/// heartbeat, plus a little slack for slow cron jobs.
pub fn push_deadline(service: &CheckableService) -> Option<DateTime<Utc>> {
    let base = service.push_base?;
    let seconds =
        service.check_interval_seconds as i64 + push_grace(service.check_interval_seconds);
    Some(base + chrono::Duration::seconds(seconds))
}

/// A tenth of the interval, at least 10 seconds.
pub fn push_grace(interval: i32) -> i64 {
    (interval as i64 / 10).max(10)
}

/// "5 minutes", "1 hour", "90 seconds".
pub fn duration_text(seconds: i32) -> String {
    let (count, unit) = if seconds % 3600 == 0 {
        (seconds / 3600, "hour")
    } else if seconds % 60 == 0 {
        (seconds / 60, "minute")
    } else {
        (seconds, "second")
    };
    if count == 1 {
        format!("1 {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

/// Turns "data.items[0].status" or "$.data.items.0.status" into a JSON
/// pointer like "/data/items/0/status".
pub fn json_pointer(path: &str) -> Result<String, String> {
    let path = path.trim();
    let path = path.strip_prefix('$').unwrap_or(path);
    let path = path.strip_prefix('.').unwrap_or(path);
    if path.is_empty() {
        return Err("Enter a path, like status or data.items[0].state.".into());
    }
    let mut pointer = String::new();
    for part in path.replace('[', ".").replace(']', "").split('.') {
        if part.is_empty() {
            return Err(format!(
                "\"{path}\" is not a valid path. Use dots, like data.status."
            ));
        }
        pointer.push('/');
        pointer.push_str(&part.replace('~', "~0").replace('/', "~1"));
    }
    Ok(pointer)
}

/// Checks a value in a JSON answer. Strings compare without quotes, other
/// values as written, so true, 3 and null work too.
fn check_json(body: &str, path: &str, expected: &str) -> Result<(), String> {
    let parsed: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "The answer is not JSON.".to_string())?;
    let pointer = json_pointer(path)?;
    let Some(value) = parsed.pointer(&pointer) else {
        return Err(format!("The JSON answer has no {path}."));
    };
    if expected.is_empty() {
        return Ok(());
    }
    let actual = match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if actual == expected {
        return Ok(());
    }
    Err(format!("{path} is \"{actual}\", not \"{expected}\"."))
}

/// ws:// and wss:// as the http:// and https:// address of the handshake.
pub fn websocket_http_url(url: &str) -> Option<String> {
    let lower = url.to_lowercase();
    if lower.starts_with("ws://") {
        Some(format!("http://{}", &url[5..]))
    } else if lower.starts_with("wss://") {
        Some(format!("https://{}", &url[6..]))
    } else {
        None
    }
}

/// Opens a WebSocket: up when the server agrees to switch protocols.
async fn check_websocket(service: &CheckableService) -> Result<Option<i32>, Failure> {
    let Some(url) = websocket_http_url(&service.url) else {
        return Err(failed("The address must start with ws:// or wss://."));
    };
    crate::services::address_guard::check_url(&url).map_err(failed)?;
    let client = own_client_for(service, true)?;
    let key = crate::secrets::base64(&crate::secrets::random_bytes(16));
    let request = build_request(&client, service, reqwest::Method::GET, &url)?
        .header(reqwest::header::CONNECTION, "Upgrade")
        .header(reqwest::header::UPGRADE, "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", key);
    let timeout = service.timeout();
    let response = request.send().await.map_err(|e| Failure {
        status_code: None,
        reason: http_error(&e, timeout),
        details: Some(error_chain(&e)),
    })?;
    let status = response.status();
    let code = status.as_u16() as i32;
    if status == reqwest::StatusCode::SWITCHING_PROTOCOLS {
        return Ok(Some(code));
    }
    let headers = response.headers().clone();
    let body = read_body(response, timeout).await.unwrap_or_default();
    Err(Failure {
        status_code: Some(code),
        reason: format!("It answered with status {code} and did not open a WebSocket."),
        details: Some(answer_details(status, &headers, &body)),
    })
}

fn http_error(error: &reqwest::Error, timeout: Duration) -> String {
    if error.is_timeout() {
        return timeout_text(timeout);
    }
    if error_chain(error).contains(crate::services::address_guard::BLOCKED_MESSAGE) {
        return crate::services::address_guard::BLOCKED_MESSAGE.into();
    }
    if error.is_redirect() {
        return crate::services::address_guard::TOO_MANY_REDIRECTS.into();
    }
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        text = inner.to_string();
        source = inner.source();
    }
    let lower = text.to_lowercase();
    if lower.contains("certificaterequired") {
        return "The server asks for a client certificate. Add one under Request.".into();
    }
    if lower.contains("certificate") {
        return format!("The certificate is not valid: {text}.");
    }
    if lower.contains("dns") || lower.contains("resolve") || lower.contains("could not be found") {
        return "The address could not be found.".into();
    }
    if lower.contains("refused") {
        return "The connection was refused.".into();
    }
    "It did not answer.".into()
}

/// "It did not answer within 10 seconds.", with the service's own timeout.
pub fn timeout_text(timeout: Duration) -> String {
    let seconds = timeout.as_secs();
    if seconds == 1 {
        return "It did not answer within 1 second.".into();
    }
    format!("It did not answer within {seconds} seconds.")
}

/// The whole answer of an address, with the service's sign-in. The sign-in
/// only goes to the host of the service itself.
pub(super) async fn fetch(
    client: &reqwest::Client,
    service: &CheckableService,
    url: &str,
    max_bytes: usize,
) -> Result<String, Failure> {
    crate::services::address_guard::check_url(url).map_err(failed)?;
    let timeout = service.timeout();
    let own_client;
    let client = if service.ignore_tls {
        own_client = own_client_for(service, false)?;
        &own_client
    } else {
        client
    };
    let mut request = client.get(url).timeout(timeout);
    if same_host(url, &service.url) {
        request = build_request(client, service, reqwest::Method::GET, url)?;
    }
    let mut response = request.send().await.map_err(|e| Failure {
        status_code: None,
        reason: http_error(&e, timeout),
        details: Some(error_chain(&e)),
    })?;
    let status = response.status();
    if !status.is_success() {
        let headers = response.headers().clone();
        let body = read_body(response, timeout).await.unwrap_or_default();
        return Err(Failure {
            status_code: Some(status.as_u16() as i32),
            reason: format!("It answered with status {}.", status.as_u16()),
            details: Some(answer_details(status, &headers, &body)),
        });
    }
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| Failure {
        status_code: None,
        reason: "The answer could not be read.".into(),
        details: Some(error_chain(&e)),
    })? {
        if bytes.len() + chunk.len() > max_bytes {
            return Err(failed(format!(
                "The answer is larger than {} MB.",
                max_bytes / 1024 / 1024
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn same_host(one: &str, other: &str) -> bool {
    let host = |url: &str| {
        reqwest::Url::parse(url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
    };
    host(one).is_some() && host(one) == host(other)
}

async fn read_body(mut response: reqwest::Response, timeout: Duration) -> anyhow::Result<String> {
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = tokio::time::timeout(timeout, response.chunk()).await?? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() >= MAX_BODY_BYTES {
            bytes.truncate(MAX_BODY_BYTES);
            break;
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Up when a connection to host:port opens.
async fn check_tcp(target: &str, timeout: Duration) -> Result<Option<i32>, Failure> {
    let addresses = crate::services::address_guard::resolve_target(target)
        .await
        .map_err(failed)?;
    match tokio::time::timeout(timeout, TcpStream::connect(addresses.as_slice())).await {
        Ok(Ok(_)) => Ok(None),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
            Err(failed("The connection was refused."))
        }
        Ok(Err(e)) => Err(failed(format!("The connection failed: {e}."))),
        Err(_) => Err(failed(timeout_text(timeout))),
    }
}

/// Up when the name has records of the chosen type, and one of them matches
/// the expected value when one is set.
async fn check_dns(service: &CheckableService) -> Result<Option<i32>, Failure> {
    let kind = service.dns_record_type.as_deref().unwrap_or("A");
    let record_type = match kind {
        "AAAA" => RecordType::AAAA,
        "CNAME" => RecordType::CNAME,
        "MX" => RecordType::MX,
        "TXT" => RecordType::TXT,
        _ => RecordType::A,
    };
    let resolver = TokioResolver::builder_tokio()
        .and_then(|builder| builder.build())
        .map_err(|e| failed(format!("DNS could not be set up: {e}.")))?;
    let timeout = service.timeout();
    let lookup = tokio::time::timeout(timeout, resolver.lookup(service.url.as_str(), record_type))
        .await
        .map_err(|_| failed(timeout_text(timeout).replacen("It", "DNS", 1)))?
        .map_err(|e| {
            if e.is_no_records_found() {
                failed(format!("There are no {kind} records."))
            } else {
                failed(format!("The lookup failed: {e}."))
            }
        })?;

    let values: Vec<String> = lookup
        .answers()
        .iter()
        .filter(|record| record.record_type() == record_type)
        .filter_map(|record| record_value(&record.data))
        .collect();
    if values.is_empty() {
        return Err(failed(format!("There are no {kind} records.")));
    }
    let Some(expected) = service
        .dns_expected
        .as_deref()
        .map(normalize)
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    if values.iter().any(|value| normalize(value) == expected) {
        return Ok(None);
    }
    Err(failed(format!(
        "The {kind} record is {} instead of {}.",
        values.join(", "),
        service.dns_expected.as_deref().unwrap_or_default()
    )))
}

fn record_value(data: &RData) -> Option<String> {
    match data {
        RData::A(address) => Some(address.to_string()),
        RData::AAAA(address) => Some(address.to_string()),
        RData::CNAME(name) => Some(name.to_string()),
        RData::MX(mx) => Some(mx.exchange.to_string()),
        RData::TXT(txt) => Some(
            txt.txt_data
                .iter()
                .map(|part| String::from_utf8_lossy(part).into_owned())
                .collect::<String>(),
        ),
        _ => None,
    }
}

/// Names compare without case and trailing dot, as DNS does.
fn normalize(value: &str) -> String {
    value.trim().trim_end_matches('.').to_lowercase()
}

/// When the certificate of an HTTPS address runs out. Only reads it, the
/// HTTPS check itself decides whether the site is up.
pub async fn certificate_expiry(url: &str) -> anyhow::Result<DateTime<Utc>> {
    let parsed = reqwest::Url::parse(url)?;
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("no host"))?
        .to_string();
    let port = parsed.port_or_known_default().unwrap_or(443);

    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));
    let name = ServerName::try_from(
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_string(),
    )?;

    let addresses = crate::services::address_guard::resolve(&host, port)
        .await
        .map_err(|message| anyhow::anyhow!(message))?;
    let stream = tokio::time::timeout(
        CERTIFICATE_TIMEOUT,
        TcpStream::connect(addresses.as_slice()),
    )
    .await??;
    let tls = tokio::time::timeout(CERTIFICATE_TIMEOUT, connector.connect(name, stream)).await??;
    let (_, connection) = tls.get_ref();
    let certificate = connection
        .peer_certificates()
        .and_then(|chain| chain.first())
        .ok_or_else(|| anyhow::anyhow!("no certificate"))?;
    let (_, parsed) = x509_parser::parse_x509_certificate(certificate.as_ref())?;
    let seconds = parsed.validity().not_after.timestamp();
    DateTime::from_timestamp(seconds, 0).ok_or_else(|| anyhow::anyhow!("bad expiry date"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_headers_one_per_line() {
        let headers =
            parse_headers("Accept: application/json\n\n  X-Api-Key:  abc:def  \n").unwrap();
        assert_eq!(headers.len(), 2);
        assert_eq!(headers["accept"], "application/json");
        assert_eq!(headers["x-api-key"], "abc:def");
    }

    #[test]
    fn refuses_bad_headers() {
        assert!(parse_headers("no colon here").is_err());
        assert!(parse_headers("Bad Name: value").is_err());
        assert!(parse_headers("").unwrap().is_empty());
    }

    #[test]
    fn upside_down_swaps_up_and_down() {
        let up = upside_down(Ok(Some(200)));
        assert_eq!(up.as_ref().err().map(|f| f.status_code), Some(Some(200)));
        let down = upside_down(Err(failed("The connection was refused.")));
        assert!(matches!(down, Ok(None)));
    }

    #[test]
    fn json_body_detection() {
        assert!(looks_like_json(r#"{"ping": true}"#));
        assert!(looks_like_json("[1, 2]"));
        assert!(!looks_like_json("{not json"));
        assert!(!looks_like_json("name=value"));
    }

    #[test]
    fn json_paths() {
        assert_eq!(json_pointer("status").unwrap(), "/status");
        assert_eq!(
            json_pointer("$.data.items[0].state").unwrap(),
            "/data/items/0/state"
        );
        assert_eq!(json_pointer("a.b/c").unwrap(), "/a/b~1c");
        assert!(json_pointer("").is_err());
        assert!(json_pointer("a..b").is_err());
    }

    #[test]
    fn json_values() {
        let body = r#"{"status":"ok","count":3,"up":true,"items":[{"state":"green"}]}"#;
        assert!(check_json(body, "status", "ok").is_ok());
        assert!(check_json(body, "count", "3").is_ok());
        assert!(check_json(body, "up", "true").is_ok());
        assert!(check_json(body, "items[0].state", "green").is_ok());
        assert!(check_json(body, "items[0].state", "").is_ok());
        assert_eq!(
            check_json(body, "status", "down").unwrap_err(),
            "status is \"ok\", not \"down\"."
        );
        assert!(check_json(body, "missing", "").is_err());
        assert!(check_json("<html>", "status", "ok").is_err());
    }

    #[test]
    fn websocket_urls() {
        assert_eq!(websocket_http_url("ws://a:1/x").unwrap(), "http://a:1/x");
        assert_eq!(websocket_http_url("WSS://a/x").unwrap(), "https://a/x");
        assert!(websocket_http_url("http://a").is_none());
    }

    #[test]
    fn durations() {
        assert_eq!(duration_text(60), "1 minute");
        assert_eq!(duration_text(300), "5 minutes");
        assert_eq!(duration_text(7200), "2 hours");
        assert_eq!(duration_text(90), "90 seconds");
        assert_eq!(push_grace(60), 10);
        assert_eq!(push_grace(3600), 360);
    }

    #[test]
    fn timeout_wording() {
        assert_eq!(
            timeout_text(Duration::from_secs(1)),
            "It did not answer within 1 second."
        );
        assert_eq!(
            timeout_text(Duration::from_secs(10)),
            "It did not answer within 10 seconds."
        );
    }
}
