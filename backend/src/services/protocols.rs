//! Checks with options of their own: brokers, databases, network devices and
//! gRPC services. Like the simple probes they speak only as much of the
//! protocol as is needed to know that the server works, and return the
//! reason in words when it doesn't.

use std::sync::Arc;
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use md5::{Digest, Md5};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::UdpSocket;
use tokio::time::timeout;

use super::address_guard;
use super::checker::{timeout_text, CheckableService};
use super::probes::connect;

/// UDP packets get lost, so a question without an answer is asked again.
const UDP_RETRY: Duration = Duration::from_secs(3);
/// No answer that is worth reading is larger than this.
const MAX_ANSWER_BYTES: usize = 1024 * 1024;
/// How long the device has been running. Every SNMP agent has it.
pub const DEFAULT_OID: &str = "1.3.6.1.2.1.1.3.0";
const STEAM_URL: &str = "https://api.steampowered.com/IGameServersService/GetServerList/v1/";

trait Connection: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Connection for T {}

pub fn handles(check_type: &str) -> bool {
    matches!(
        check_type,
        "snmp" | "radius" | "steam" | "mqtt" | "kafka" | "grpc" | "sqlserver" | "mongodb"
    )
}

/// `secret` is the decrypted password, community or key, empty without one.
pub async fn run(
    client: &reqwest::Client,
    service: &CheckableService,
    secret: &str,
    limit: Duration,
) -> Result<(), String> {
    let check = async {
        match service.check_type.as_str() {
            "snmp" => snmp(service, secret).await,
            "radius" => radius(service, secret).await,
            "steam" => steam(client, service, secret).await,
            "mqtt" => mqtt(service, secret).await,
            "kafka" => kafka(service).await,
            "grpc" => grpc(service).await,
            "sqlserver" => sqlserver(service).await,
            "mongodb" => mongodb(service).await,
            other => Err(format!("Unknown check type {other}.")),
        }
    };
    match timeout(limit, check).await {
        Ok(result) => result,
        Err(_) => Err(silence_text(service, limit)),
    }
}

/// SNMP and RADIUS servers say nothing at all to someone with a wrong secret.
fn silence_text(service: &CheckableService, limit: Duration) -> String {
    let text = timeout_text(limit);
    match service.check_type.as_str() {
        "snmp" => format!("{text} A wrong community gives no answer either."),
        "radius" => {
            format!("{text} A wrong shared secret or an unknown client gives no answer either.")
        }
        "mqtt" => match query(service) {
            Some(topic) => format!(
                "No message arrived on {topic} within {} seconds.",
                limit.as_secs()
            ),
            None => text,
        },
        _ => text,
    }
}

fn query(service: &CheckableService) -> Option<&str> {
    service
        .probe_query
        .as_deref()
        .filter(|text| !text.is_empty())
}

async fn open(service: &CheckableService, alpn: &[&[u8]]) -> Result<Box<dyn Connection>, String> {
    let stream = connect(&service.url).await?;
    if !service.use_tls {
        return Ok(Box::new(stream));
    }
    let host = service
        .url
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(&service.url)
        .trim_matches(['[', ']']);
    let name = tokio_rustls::rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| "The host name is not valid for TLS.".to_string())?;
    let config = tls_config(service.ignore_tls, alpn)?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .map_err(|e| tls_failure(&e))?;
    Ok(Box::new(tls))
}

fn tls_failure(error: &std::io::Error) -> String {
    use tokio_rustls::rustls::{CertificateError, Error};
    let cause = error.get_ref().and_then(|e| e.downcast_ref::<Error>());
    let reason = match cause {
        Some(Error::InvalidCertificate(reason)) => reason,
        _ => return format!("The TLS connection failed: {error}."),
    };
    match reason {
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => {
            "The certificate has expired.".to_string()
        }
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
            "The certificate is for another host name.".to_string()
        }
        _ => "The certificate is not trusted. For a self-signed one, turn on Ignore certificate errors.".to_string(),
    }
}

fn tls_config(
    ignore_errors: bool,
    alpn: &[&[u8]],
) -> Result<tokio_rustls::rustls::ClientConfig, String> {
    use tokio_rustls::rustls::{crypto::ring, ClientConfig, RootCertStore};
    let builder = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS could not be set up: {e}."))?;
    let mut config = if ignore_errors {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate))
            .with_no_client_auth()
    } else {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        builder.with_root_certificates(roots).with_no_client_auth()
    };
    config.alpn_protocols = alpn.iter().map(|name| name.to_vec()).collect();
    Ok(config)
}

/// For services with "Ignore certificate errors" on.
#[derive(Debug)]
struct AnyCertificate;

mod any_certificate {
    use tokio_rustls::rustls::client::danger::{
        HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
    };
    use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use tokio_rustls::rustls::{crypto::ring, DigitallySignedStruct, Error, SignatureScheme};

    impl ServerCertVerifier for super::AnyCertificate {
        fn verify_server_cert(
            &self,
            _end_entity: &CertificateDer<'_>,
            _intermediates: &[CertificateDer<'_>],
            _server_name: &ServerName<'_>,
            _ocsp_response: &[u8],
            _now: UnixTime,
        ) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn verify_tls13_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            ring::default_provider()
                .signature_verification_algorithms
                .supported_schemes()
        }
    }
}

async fn send(stream: &mut Box<dyn Connection>, bytes: &[u8]) -> Result<(), String> {
    stream
        .write_all(bytes)
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;
    stream
        .flush()
        .await
        .map_err(|e| format!("The connection failed: {e}."))
}

async fn read<const N: usize>(
    stream: &mut Box<dyn Connection>,
    server: &str,
) -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    stream
        .read_exact(&mut bytes)
        .await
        .map_err(|_| format!("It closed the connection without answering like {server}."))?;
    Ok(bytes)
}

/// Sends until an answer comes that `accept` takes. Other packets, like a
/// late answer to an older question, are skipped.
async fn ask_udp<T>(
    target: &str,
    request: &[u8],
    accept: impl Fn(&[u8]) -> Option<T>,
) -> Result<T, String> {
    let address = address_guard::resolve_target(target)
        .await?
        .into_iter()
        .next()
        .ok_or("The host name could not be found.")?;
    let local = if address.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(local)
        .await
        .map_err(|e| format!("Could not open a UDP socket: {e}."))?;
    socket
        .connect(address)
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;
    let mut buffer = vec![0u8; 65_535];
    loop {
        socket
            .send(request)
            .await
            .map_err(|e| format!("Sending failed: {e}."))?;
        let answer = async {
            loop {
                let size = socket.recv(&mut buffer).await?;
                if let Some(value) = accept(&buffer[..size]) {
                    return Ok::<T, std::io::Error>(value);
                }
            }
        };
        match timeout(UDP_RETRY, answer).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(_)) => return Err("Nothing answered on this port.".to_string()),
            Err(_) => continue,
        }
    }
}

// SNMP

/// One tag, length and value of ASN.1 BER.
fn ber(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let length = content.len();
    if length < 128 {
        out.push(length as u8);
    } else {
        let bytes = length.to_be_bytes();
        let start = bytes.iter().position(|b| *b != 0).unwrap_or(0);
        out.push(0x80 | (bytes.len() - start) as u8);
        out.extend_from_slice(&bytes[start..]);
    }
    out.extend_from_slice(content);
    out
}

/// Splits the first value off: its tag, its content and what follows.
fn read_ber(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = data.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let mut length = first as usize;
    if first & 0x80 != 0 {
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        length = rest[..count]
            .iter()
            .fold(0, |sum, byte| (sum << 8) | *byte as usize);
        rest = &rest[count..];
    }
    if rest.len() < length {
        return None;
    }
    Some((tag, &rest[..length], &rest[length..]))
}

/// "1.3.6.1.2.1.1.3.0" as the bytes of an object identifier.
pub fn encode_oid(oid: &str) -> Option<Vec<u8>> {
    let parts: Vec<u32> = oid
        .trim()
        .trim_start_matches('.')
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [first, second, rest @ ..] = parts.as_slice() else {
        return None;
    };
    if *first > 2 || (*first < 2 && *second > 39) || parts.len() > 128 {
        return None;
    }
    let mut out = Vec::new();
    let mut push = |value: u32| {
        let mut shift = 28;
        while shift > 0 && value >> shift == 0 {
            shift -= 7;
        }
        while shift > 0 {
            out.push((value >> shift) as u8 & 0x7f | 0x80);
            shift -= 7;
        }
        out.push(value as u8 & 0x7f);
    };
    push((first * 40).checked_add(*second)?);
    rest.iter().for_each(|part| push(*part));
    Some(out)
}

fn decode_oid(bytes: &[u8]) -> String {
    let mut parts: Vec<u64> = Vec::new();
    let mut value = 0u64;
    for byte in bytes {
        value = (value << 7) | (byte & 0x7f) as u64;
        if byte & 0x80 == 0 {
            if parts.is_empty() {
                let first = (value / 40).min(2);
                parts.push(first);
                value -= first * 40;
            }
            parts.push(value);
            value = 0;
        }
    }
    let texts: Vec<String> = parts.iter().map(u64::to_string).collect();
    texts.join(".")
}

/// An SNMP value as text, the way it is compared and shown.
fn snmp_text(tag: u8, content: &[u8]) -> String {
    match tag {
        0x02 => {
            let start = if content.first().is_some_and(|b| b & 0x80 != 0) {
                -1i64
            } else {
                0
            };
            let number = content
                .iter()
                .fold(start, |sum, byte| (sum << 8) | *byte as i64);
            number.to_string()
        }
        0x06 => decode_oid(content),
        0x40 if content.len() == 4 => {
            let parts: Vec<String> = content.iter().map(u8::to_string).collect();
            parts.join(".")
        }
        // Counters, gauges and the time a device runs.
        0x41 | 0x42 | 0x43 | 0x46 => content
            .iter()
            .fold(0u64, |sum, byte| (sum << 8) | *byte as u64)
            .to_string(),
        _ => match std::str::from_utf8(content) {
            Ok(text) if !text.chars().any(|c| c.is_control() && !c.is_whitespace()) => {
                text.trim().to_string()
            }
            _ => hex::encode(content),
        },
    }
}

fn snmp_request(community: &str, oid: &[u8], id: u32) -> Vec<u8> {
    let binding = ber(0x30, &[ber(0x06, oid), ber(0x05, &[])].concat());
    let get = [
        ber(0x02, &id.to_be_bytes()),
        ber(0x02, &[0]),
        ber(0x02, &[0]),
        ber(0x30, &binding),
    ]
    .concat();
    let message = [
        ber(0x02, &[1]),
        ber(0x04, community.as_bytes()),
        ber(0xa0, &get),
    ]
    .concat();
    ber(0x30, &message)
}

/// The value in the answer to request `id`, or why there is none. None for a
/// packet that isn't that answer.
fn snmp_answer(packet: &[u8], id: u32) -> Option<Result<(u8, Vec<u8>), String>> {
    let (_, message, _) = read_ber(packet)?;
    let (_, _version, rest) = read_ber(message)?;
    let (_, _community, rest) = read_ber(rest)?;
    let (0xa2, response, _) = read_ber(rest)? else {
        return None;
    };
    let (_, answered, rest) = read_ber(response)?;
    if answered != id.to_be_bytes() {
        return None;
    }
    let (_, status, rest) = read_ber(rest)?;
    let (_, _index, rest) = read_ber(rest)?;
    if status.iter().any(|byte| *byte != 0) {
        return Some(Err(format!(
            "It answered with SNMP error {}.",
            snmp_text(0x02, status)
        )));
    }
    let (_, bindings, _) = read_ber(rest)?;
    let (_, binding, _) = read_ber(bindings)?;
    let (_, _oid, rest) = read_ber(binding)?;
    let (tag, value, _) = read_ber(rest)?;
    Some(Ok((tag, value.to_vec())))
}

/// Up when the device answers an SNMP v2c question for one value, and the
/// value is the expected one.
async fn snmp(service: &CheckableService, secret: &str) -> Result<(), String> {
    let community = if secret.is_empty() { "public" } else { secret };
    let oid = query(service).unwrap_or(DEFAULT_OID);
    let encoded = encode_oid(oid).ok_or("The OID is not valid.")?;
    // A leading zero bit keeps the number positive and four bytes long.
    let id = (rand::random::<u32>() & 0x3fff_ffff) | 0x4000_0000;
    let request = snmp_request(community, &encoded, id);
    let (tag, value) = ask_udp(&service.url, &request, |packet| snmp_answer(packet, id)).await??;
    if (0x80..=0x82).contains(&tag) {
        return Err(format!("It has no value at {oid}."));
    }
    let Some(expected) = service
        .json_expected
        .as_deref()
        .filter(|text| !text.is_empty())
    else {
        return Ok(());
    };
    let text = snmp_text(tag, &value);
    if text == expected {
        return Ok(());
    }
    let shown: String = text.chars().take(100).collect();
    Err(format!(
        "The value at {oid} is \"{shown}\", expected \"{expected}\"."
    ))
}

// RADIUS

const ACCESS_REQUEST: u8 = 1;
const STATUS_SERVER: u8 = 12;

/// Without a username it asks for the server's status. With one it tries to
/// sign in with a random password, for servers that don't know that question.
fn radius_request(
    username: Option<&str>,
    secret: &str,
    id: u8,
    authenticator: &[u8; 16],
) -> Vec<u8> {
    let mut packet = vec![STATUS_SERVER, id, 0, 0];
    packet.extend_from_slice(authenticator);
    let mut attribute = |kind: u8, value: &[u8]| {
        packet.push(kind);
        packet.push(value.len() as u8 + 2);
        packet.extend_from_slice(value);
    };
    attribute(32, b"AeroStatus");
    if let Some(username) = username {
        attribute(1, username.as_bytes());
        // A hidden password is as random as its key, so random bytes do.
        attribute(2, &rand::random::<[u8; 16]>());
    }
    // Message-Authenticator: counted as zeros, filled in at the end.
    attribute(80, &[0; 16]);
    if username.is_some() {
        packet[0] = ACCESS_REQUEST;
    }
    let length = packet.len();
    packet[2..4].copy_from_slice(&(length as u16).to_be_bytes());
    let mut mac = Hmac::<Md5>::new_from_slice(secret.as_bytes()).expect("any key length works");
    mac.update(&packet);
    packet[length - 16..].copy_from_slice(&mac.finalize().into_bytes());
    packet
}

/// The answer's code, when it answers `id` and was made with the secret.
fn radius_answer(packet: &[u8], id: u8, secret: &str, authenticator: &[u8; 16]) -> Option<u8> {
    if packet.len() < 20 || packet[1] != id {
        return None;
    }
    let length = u16::from_be_bytes([packet[2], packet[3]]) as usize;
    if length < 20 || length > packet.len() {
        return None;
    }
    let mut hash = Md5::new();
    hash.update(&packet[..4]);
    hash.update(authenticator);
    hash.update(&packet[20..length]);
    hash.update(secret.as_bytes());
    (hash.finalize()[..] == packet[4..20]).then_some(packet[0])
}

/// Up when the server gives an answer that was made with the shared secret.
/// A refused sign-in is an answer too.
async fn radius(service: &CheckableService, secret: &str) -> Result<(), String> {
    let id: u8 = rand::random();
    let authenticator: [u8; 16] = rand::random();
    let username = service
        .auth_username
        .as_deref()
        .filter(|name| !name.is_empty());
    let request = radius_request(username, secret, id, &authenticator);
    ask_udp(&service.url, &request, |packet| {
        radius_answer(packet, id, secret, &authenticator)
    })
    .await
    .map(|_code| ())
}

// Steam

/// Up when Steam's server list has the server. For game servers whose query
/// port is closed to the outside.
async fn steam(
    client: &reqwest::Client,
    service: &CheckableService,
    key: &str,
) -> Result<(), String> {
    let address = address_guard::resolve_target(&service.url)
        .await?
        .into_iter()
        .find(|address| address.is_ipv4())
        .ok_or("Steam only lists servers with an IPv4 address.")?;
    let filter = format!("\\gameaddr\\{}", address.ip());
    let response = client
        .get(STEAM_URL)
        .query(&[("key", key), ("filter", &filter)])
        .send()
        .await
        // Without the address, which has the key in it.
        .map_err(|e| format!("Steam could not be reached: {}.", e.without_url()))?;
    let status = response.status();
    if status == 401 || status == 403 {
        return Err("Steam refused the Web API key.".to_string());
    }
    if !status.is_success() {
        return Err(format!("Steam answered with status {}.", status.as_u16()));
    }
    let list: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "Steam sent an answer that could not be read.".to_string())?;
    if steam_lists(&list, address.port()) {
        Ok(())
    } else {
        Err("Steam's server list does not have this server.".to_string())
    }
}

/// `addr` holds the query port, `gameport` the port players use.
fn steam_lists(list: &serde_json::Value, port: u16) -> bool {
    let Some(servers) = list["response"]["servers"].as_array() else {
        return false;
    };
    servers.iter().any(|server| {
        let query_port = server["addr"]
            .as_str()
            .and_then(|addr| addr.rsplit_once(':'))
            .and_then(|(_, port)| port.parse::<u16>().ok());
        query_port == Some(port) || server["gameport"].as_u64() == Some(port as u64)
    })
}

// MQTT

const MQTT: &str = "an MQTT broker";

fn mqtt_packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut packet = vec![kind];
    let mut length = body.len();
    loop {
        let byte = (length % 128) as u8;
        length /= 128;
        if length == 0 {
            packet.push(byte);
            break;
        }
        packet.push(byte | 0x80);
    }
    packet.extend_from_slice(body);
    packet
}

fn mqtt_text(text: &str) -> Vec<u8> {
    let mut out = (text.len() as u16).to_be_bytes().to_vec();
    out.extend_from_slice(text.as_bytes());
    out
}

fn mqtt_connect(username: Option<&str>, password: &str) -> Vec<u8> {
    let mut flags = 0x02;
    let mut body = mqtt_text("MQTT");
    let client_id = format!("aerostatus-{}", hex::encode(rand::random::<[u8; 6]>()));
    let mut payload = mqtt_text(&client_id);
    if let Some(username) = username {
        flags |= 0x80;
        payload.extend(mqtt_text(username));
        if !password.is_empty() {
            flags |= 0x40;
            payload.extend(mqtt_text(password));
        }
    }
    // Protocol level 4 is MQTT 3.1.1, then the flags and the keep alive.
    body.extend_from_slice(&[4, flags, 0, 120]);
    body.extend(payload);
    mqtt_packet(0x10, &body)
}

async fn read_mqtt(stream: &mut Box<dyn Connection>) -> Result<(u8, Vec<u8>), String> {
    let [kind] = read::<1>(stream, MQTT).await?;
    let mut length = 0usize;
    for position in 0..4 {
        let [byte] = read::<1>(stream, MQTT).await?;
        length |= ((byte & 0x7f) as usize) << (7 * position);
        if byte & 0x80 == 0 {
            break;
        }
    }
    if length > MAX_ANSWER_BYTES {
        return Err("It sent a message that is too large to read.".to_string());
    }
    let mut body = vec![0u8; length];
    stream
        .read_exact(&mut body)
        .await
        .map_err(|_| format!("It closed the connection without answering like {MQTT}."))?;
    Ok((kind, body))
}

/// The text of a PUBLISH packet, after its topic and packet number.
fn mqtt_message(kind: u8, body: &[u8]) -> Option<String> {
    let topic = u16::from_be_bytes([*body.first()?, *body.get(1)?]) as usize;
    let mut start = 2 + topic;
    if kind & 0x06 != 0 {
        start += 2;
    }
    Some(String::from_utf8_lossy(body.get(start..)?).into_owned())
}

/// Up when the broker answers. With a username the sign-in must work too,
/// and with a topic a message has to arrive.
async fn mqtt(service: &CheckableService, password: &str) -> Result<(), String> {
    let username = service
        .auth_username
        .as_deref()
        .filter(|name| !name.is_empty());
    let topic = query(service);
    let mut stream = open(service, &[]).await?;
    send(&mut stream, &mqtt_connect(username, password)).await?;
    let (kind, body) = read_mqtt(&mut stream).await?;
    if kind != 0x20 || body.len() < 2 {
        return Err(format!("It did not answer like {MQTT}."));
    }
    match body[1] {
        0 => {}
        3 => return Err("The broker says it is not available.".to_string()),
        // Any other refusal still comes from a broker that works.
        _ if username.is_none() && topic.is_none() => return Ok(()),
        4 | 5 if username.is_none() => {
            return Err("The broker asks for a username and password.".to_string())
        }
        4 | 5 => return Err("The broker refused the username or password.".to_string()),
        code => return Err(format!("The broker refused the connection (code {code}).")),
    }
    let result = match topic {
        Some(topic) => mqtt_wait(&mut stream, topic, service.keyword.as_deref()).await,
        None => Ok(()),
    };
    // Says goodbye, so the broker doesn't log a broken connection.
    let _ = send(&mut stream, &[0xe0, 0]).await;
    result
}

async fn mqtt_wait(
    stream: &mut Box<dyn Connection>,
    topic: &str,
    keyword: Option<&str>,
) -> Result<(), String> {
    let mut body = vec![0, 1];
    body.extend(mqtt_text(topic));
    body.push(0);
    send(stream, &mqtt_packet(0x82, &body)).await?;
    loop {
        let (kind, body) = read_mqtt(stream).await?;
        if kind == 0x90 && body.get(2) == Some(&0x80) {
            return Err(format!("The broker does not allow reading {topic}."));
        }
        if kind & 0xf0 != 0x30 {
            continue;
        }
        let Some(message) = mqtt_message(kind, &body) else {
            return Err("It sent a message that could not be read.".to_string());
        };
        let Some(keyword) = keyword.filter(|word| !word.is_empty()) else {
            return Ok(());
        };
        if message.to_lowercase().contains(&keyword.to_lowercase()) {
            return Ok(());
        }
        let shown: String = message.chars().take(100).collect();
        return Err(format!(
            "The message on {topic} does not contain \"{keyword}\", it is \"{shown}\"."
        ));
    }
}

// Kafka

/// Up when the broker says which requests it knows. Brokers answer that
/// before anyone signs in.
async fn kafka(service: &CheckableService) -> Result<(), String> {
    const KAFKA: &str = "a Kafka broker";
    let id: i32 = rand::random();
    let client = b"aerostatus";
    let mut body = Vec::new();
    // ApiVersions, version 0.
    body.extend_from_slice(&18i16.to_be_bytes());
    body.extend_from_slice(&0i16.to_be_bytes());
    body.extend_from_slice(&id.to_be_bytes());
    body.extend_from_slice(&(client.len() as i16).to_be_bytes());
    body.extend_from_slice(client);
    let mut request = (body.len() as i32).to_be_bytes().to_vec();
    request.extend(body);

    let mut stream = open(service, &[]).await?;
    send(&mut stream, &request).await?;
    let size = i32::from_be_bytes(read::<4>(&mut stream, KAFKA).await?);
    if !(10..=MAX_ANSWER_BYTES as i32).contains(&size) {
        return Err(format!("It did not answer like {KAFKA}."));
    }
    let answered = i32::from_be_bytes(read::<4>(&mut stream, KAFKA).await?);
    let error = i16::from_be_bytes(read::<2>(&mut stream, KAFKA).await?);
    if answered != id {
        return Err(format!("It did not answer like {KAFKA}."));
    }
    if error != 0 {
        return Err(format!("The broker answered with Kafka error {error}."));
    }
    Ok(())
}

// SQL Server

/// Up when the server answers the opening question of its protocol, which
/// comes before signing in.
async fn sqlserver(service: &CheckableService) -> Result<(), String> {
    const SERVER: &str = "a SQL Server";
    // Two options, each with its place and length: the version of the client
    // and "encryption is not supported".
    let options: [u8; 18] = [0, 0, 11, 0, 6, 1, 0, 17, 0, 1, 0xff, 0, 0, 0, 0, 0, 0, 2];
    let length = (options.len() + 8) as u16;
    let mut request = vec![0x12, 1];
    request.extend_from_slice(&length.to_be_bytes());
    request.extend_from_slice(&[0, 0, 1, 0]);
    request.extend_from_slice(&options);

    let mut stream = open(service, &[]).await?;
    send(&mut stream, &request).await?;
    let header = read::<9>(&mut stream, SERVER).await?;
    // A normal answer packet that starts with the version option.
    if header[0] == 0x04 && header[8] == 0 {
        Ok(())
    } else {
        Err(format!("It did not answer like {SERVER}."))
    }
}

// MongoDB

/// Up when the server answers hello, which works without signing in.
async fn mongodb(service: &CheckableService) -> Result<(), String> {
    const SERVER: &str = "a MongoDB server";
    const OP_MSG: i32 = 2013;
    let mut document = vec![0u8; 4];
    document.extend_from_slice(b"\x10hello\0\x01\0\0\0");
    document.extend_from_slice(b"\x02$db\0\x06\0\0\0admin\0");
    document.push(0);
    let size = document.len() as i32;
    document[..4].copy_from_slice(&size.to_le_bytes());

    let id: i32 = rand::random();
    let mut request = Vec::new();
    for number in [21 + size, id, 0, OP_MSG, 0] {
        request.extend_from_slice(&number.to_le_bytes());
    }
    request.push(0);
    request.extend(document);

    let mut stream = open(service, &[]).await?;
    send(&mut stream, &request).await?;
    let header = read::<16>(&mut stream, SERVER).await?;
    let number = |at: usize| {
        i32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
    };
    if number(8) == id && number(12) == OP_MSG {
        Ok(())
    } else {
        Err(format!("It did not answer like {SERVER}."))
    }
}

// gRPC

/// Up when the standard health service says SERVING. Without a service name
/// a server that has no health service counts too, since it did answer.
async fn grpc(service: &CheckableService) -> Result<(), String> {
    let stream = open(service, &[b"h2"]).await?;
    let (sender, connection) = h2::client::handshake(stream)
        .await
        .map_err(|_| "It did not answer like a gRPC server.".to_string())?;
    let name = query(service);
    let exchange = grpc_health(service, name, sender);
    tokio::pin!(exchange);
    let (code, message, status) = tokio::select! {
        biased;
        answer = &mut exchange => answer?,
        _ = connection => exchange.await?,
    };
    match code {
        0 => match status {
            1 => Ok(()),
            2 => Err("The health service says NOT_SERVING.".to_string()),
            3 => Err("The health service does not know this service.".to_string()),
            _ => Err("The health service says UNKNOWN.".to_string()),
        },
        5 => Err("The health service does not know this service.".to_string()),
        12 if name.is_none() => Ok(()),
        12 => Err("The server has no health service (grpc.health.v1.Health).".to_string()),
        _ if message.is_empty() => Err(format!("It answered with gRPC status {code}.")),
        _ => Err(format!("It answered with gRPC status {code}: {message}.")),
    }
}

/// The gRPC status with its message, and the serving status from the answer.
async fn grpc_health(
    service: &CheckableService,
    name: Option<&str>,
    sender: h2::client::SendRequest<bytes::Bytes>,
) -> Result<(u32, String, u8), String> {
    let broken = |e: h2::Error| format!("The connection failed: {e}.");
    let mut sender = sender.ready().await.map_err(broken)?;
    let scheme = if service.use_tls { "https" } else { "http" };
    let request = http::Request::post(format!(
        "{scheme}://{}/grpc.health.v1.Health/Check",
        service.url
    ))
    .header("content-type", "application/grpc")
    .header("te", "trailers")
    .header("user-agent", super::scheduler::USER_AGENT)
    .body(())
    .map_err(|_| "The address is not valid for gRPC.".to_string())?;
    let (response, mut body) = sender.send_request(request, false).map_err(broken)?;
    body.send_data(grpc_request(name.unwrap_or("")).into(), true)
        .map_err(broken)?;

    let response = response.await.map_err(broken)?;
    if response.status() != 200 {
        return Err(format!(
            "It answered with HTTP status {} instead of gRPC.",
            response.status().as_u16()
        ));
    }
    let (parts, mut stream) = response.into_parts();
    let mut data = Vec::new();
    while let Some(chunk) = stream.data().await {
        let chunk = chunk.map_err(broken)?;
        let _ = stream.flow_control().release_capacity(chunk.len());
        data.extend_from_slice(&chunk);
        if data.len() > 64 * 1024 {
            return Err("It did not answer like a gRPC health service.".to_string());
        }
    }
    let trailers = stream.trailers().await.map_err(broken)?;
    // An answer without a body has the status in its headers.
    let headers = trailers.unwrap_or(parts.headers);
    let text = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
    };
    let code = text("grpc-status")
        .parse()
        .map_err(|_| "It did not answer like a gRPC server.".to_string())?;
    let message: String = text("grpc-message").chars().take(200).collect();
    // Five bytes in front, then field 1 of the message as a number.
    let status = match data.get(5..7) {
        Some([0x08, status]) => *status,
        _ => 0,
    };
    Ok((code, message, status))
}

/// HealthCheckRequest with the service name as field 1, in a gRPC frame.
fn grpc_request(name: &str) -> Vec<u8> {
    let mut message = Vec::new();
    if !name.is_empty() {
        message.push(0x0a);
        let mut length = name.len();
        while length > 127 {
            message.push((length & 0x7f) as u8 | 0x80);
            length >>= 7;
        }
        message.push(length as u8);
        message.extend_from_slice(name.as_bytes());
    }
    let mut frame = vec![0];
    frame.extend_from_slice(&(message.len() as u32).to_be_bytes());
    frame.extend(message);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oids_go_both_ways() {
        let bytes = encode_oid(".1.3.6.1.4.1.8072.3.2.10").unwrap();
        assert_eq!(
            bytes,
            [0x2b, 6, 1, 4, 1, 0xbf, 0x08, 3, 2, 10],
            "8072 takes two bytes"
        );
        assert_eq!(decode_oid(&bytes), "1.3.6.1.4.1.8072.3.2.10");
        assert_eq!(
            decode_oid(&encode_oid("2.999.4294967295").unwrap()),
            "2.999.4294967295"
        );
        for wrong in ["", "1", "1.x", "3.1", "1.40", "1.3.6."] {
            assert!(encode_oid(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn ber_lengths() {
        for size in [0, 127, 128, 255, 256, 70_000] {
            let packed = ber(4, &vec![7; size]);
            let (tag, content, rest) = read_ber(&packed).unwrap();
            assert_eq!((tag, content.len(), rest.len()), (4, size, 0));
        }
        assert!(read_ber(&[4, 5, 1]).is_none());
        assert!(read_ber(&[4, 0x85, 1, 1, 1, 1, 1]).is_none());
    }

    #[test]
    fn snmp_values_as_text() {
        assert_eq!(snmp_text(0x02, &[0xff]), "-1");
        assert_eq!(snmp_text(0x02, &[1, 0]), "256");
        assert_eq!(snmp_text(0x43, &[0xff, 0xff]), "65535");
        assert_eq!(snmp_text(0x40, &[10, 0, 0, 1]), "10.0.0.1");
        assert_eq!(snmp_text(0x04, b"router "), "router");
        assert_eq!(snmp_text(0x04, &[0, 0x1b, 0xff]), "001bff");
    }

    #[test]
    fn snmp_only_takes_its_own_answer() {
        let oid = encode_oid(DEFAULT_OID).unwrap();
        let id = 0x4000_0001;
        let mut packet = snmp_request("public", &oid, id);
        assert!(
            snmp_answer(&packet, id).is_none(),
            "a question is no answer"
        );
        let at = packet.iter().position(|byte| *byte == 0xa0).unwrap();
        packet[at] = 0xa2;
        assert_eq!(snmp_answer(&packet, id), Some(Ok((0x05, vec![]))));
        assert!(snmp_answer(&packet, id + 1).is_none());
        for end in 0..packet.len() {
            assert!(snmp_answer(&packet[..end], id).is_none());
        }
    }

    #[test]
    fn radius_answers_need_the_secret() {
        let authenticator = [7u8; 16];
        let status = radius_request(None, "s3cret", 5, &authenticator);
        assert_eq!((status[0], status[3] as usize), (12, status.len()));
        let sign_in = radius_request(Some("monitor"), "s3cret", 5, &authenticator);
        assert_eq!((sign_in[0], sign_in[3] as usize), (1, sign_in.len()));

        let mut answer = vec![2, 5, 0, 20];
        let mut hash = Md5::new();
        hash.update(&answer);
        hash.update(authenticator);
        hash.update(b"s3cret");
        answer.extend_from_slice(&hash.finalize());
        assert_eq!(radius_answer(&answer, 5, "s3cret", &authenticator), Some(2));
        assert_eq!(radius_answer(&answer, 5, "other", &authenticator), None);
        assert_eq!(radius_answer(&answer, 6, "s3cret", &authenticator), None);
    }

    #[test]
    fn steam_matches_either_port() {
        let list = serde_json::json!({ "response": { "servers": [
            { "addr": "203.0.113.5:27016", "gameport": 27015 }
        ] } });
        assert!(steam_lists(&list, 27015));
        assert!(steam_lists(&list, 27016));
        assert!(!steam_lists(&list, 27017));
        assert!(!steam_lists(&serde_json::json!({ "response": {} }), 27015));
    }

    #[test]
    fn mqtt_packets() {
        assert_eq!(mqtt_packet(0x30, &[0; 200])[..3], [0x30, 0xc8, 1]);
        let body = [&mqtt_text("a/b")[..], b"on"].concat();
        assert_eq!(mqtt_message(0x31, &body).as_deref(), Some("on"));
        let body = [&mqtt_text("a/b")[..], &[0, 1], b"on"].concat();
        assert_eq!(mqtt_message(0x32, &body).as_deref(), Some("on"));
        assert!(mqtt_message(0x30, &[0, 9, 1]).is_none());
    }

    #[test]
    fn grpc_frames() {
        assert_eq!(grpc_request(""), [0, 0, 0, 0, 0]);
        assert_eq!(grpc_request("ab"), [0, 0, 0, 0, 4, 0x0a, 2, b'a', b'b']);
    }
}
