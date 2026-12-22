//! Checks that speak a little of a real protocol: ping, databases, mail
//! servers and game servers. Each one returns the reason in words when the service is down.
//! None of them need a password: an answer that says "log in first" still
//! proves the server is up.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

/// Default port per check type, used when only a host is given.
pub fn default_port(check_type: &str) -> Option<u16> {
    match check_type {
        "postgres" => Some(5432),
        "mysql" => Some(3306),
        "redis" => Some(6379),
        "minecraft" => Some(25565),
        "bedrock" => Some(19132),
        "source" => Some(27015),
        "smtp" => Some(25),
        "imap" => Some(143),
        "pop3" => Some(110),
        "snmp" => Some(161),
        "radius" => Some(1812),
        "steam" => Some(27015),
        "mqtt" => Some(1883),
        "kafka" => Some(9092),
        "grpc" => Some(50051),
        "sqlserver" => Some(1433),
        "mongodb" => Some(27017),
        _ => None,
    }
}

pub async fn run(check_type: &str, target: &str, limit: Duration) -> Result<(), String> {
    match timeout(limit, probe(check_type, target, limit)).await {
        Ok(result) => result,
        Err(_) => Err(crate::services::checker::timeout_text(limit)),
    }
}

async fn probe(check_type: &str, target: &str, limit: Duration) -> Result<(), String> {
    match check_type {
        "ping" => ping(target, limit).await,
        "postgres" => postgres(target).await,
        "mysql" => mysql(target).await,
        "redis" => redis(target).await,
        "minecraft" => minecraft(target).await,
        "bedrock" => bedrock(target).await,
        "source" => source(target).await,
        "smtp" => mail(target, "220", "an SMTP").await,
        "imap" => mail(target, "* OK", "an IMAP").await,
        "pop3" => mail(target, "+OK", "a POP3").await,
        _ => Err(format!("Unknown check type {check_type}.")),
    }
}

async fn resolve(target: &str) -> Result<SocketAddr, String> {
    crate::services::address_guard::resolve_target(target)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| "The host name could not be found.".to_string())
}

pub(super) async fn connect(target: &str) -> Result<TcpStream, String> {
    let addresses = crate::services::address_guard::resolve_target(target).await?;
    match TcpStream::connect(addresses.as_slice()).await {
        Ok(stream) => Ok(stream),
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
            Err("The connection was refused.".to_string())
        }
        Err(e) => Err(format!("The connection failed: {e}.")),
    }
}

/// Up when the host answers an ICMP echo. Uses an unprivileged ICMP socket,
/// which Docker allows by default.
async fn ping(host: &str, limit: Duration) -> Result<(), String> {
    let ip: IpAddr = match host.trim_matches(['[', ']']).parse() {
        Ok(ip) => ip,
        Err(_) => resolve(&format!("{host}:0")).await?.ip(),
    };
    if !crate::services::address_guard::allowed(ip) {
        return Err(crate::services::address_guard::BLOCKED_MESSAGE.to_string());
    }
    let config = match ip {
        IpAddr::V4(_) => surge_ping::Config::default(),
        IpAddr::V6(_) => surge_ping::Config::builder()
            .kind(surge_ping::ICMP::V6)
            .build(),
    };
    let client = surge_ping::Client::new(&config).map_err(|e| {
        tracing::warn!("Could not open an ICMP socket: {e}");
        "This server is not allowed to send pings. See Troubleshooting in the docs.".to_string()
    })?;
    let mut pinger = client
        .pinger(ip, surge_ping::PingIdentifier(rand::random()))
        .await;
    pinger.timeout(limit);
    match pinger.ping(surge_ping::PingSequence(0), &[0; 16]).await {
        Ok(_) => Ok(()),
        Err(surge_ping::SurgeError::Timeout { .. }) => {
            Err(crate::services::checker::timeout_text(limit).replace("answer", "answer the ping"))
        }
        Err(e) => Err(format!("The ping failed: {e}.")),
    }
}

/// Up when the server answers PostgreSQL's SSL request with yes or no.
async fn postgres(target: &str) -> Result<(), String> {
    let mut stream = connect(target).await?;
    stream
        .write_all(&[0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f])
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;
    let mut answer = [0u8; 1];
    stream
        .read_exact(&mut answer)
        .await
        .map_err(|_| "It closed the connection without answering like PostgreSQL.".to_string())?;
    if answer[0] == b'S' || answer[0] == b'N' {
        Ok(())
    } else {
        Err("It did not answer like a PostgreSQL server.".to_string())
    }
}

/// Up when the server greets with a MySQL or MariaDB handshake, or with an
/// error packet such as "host is not allowed", which still means it runs.
async fn mysql(target: &str) -> Result<(), String> {
    let mut stream = connect(target).await?;
    let mut header = [0u8; 5];
    stream
        .read_exact(&mut header)
        .await
        .map_err(|_| "It closed the connection without a MySQL greeting.".to_string())?;
    if header[4] == 0x0a || header[4] == 0xff {
        Ok(())
    } else {
        Err("It did not greet like a MySQL or MariaDB server.".to_string())
    }
}

/// Up when the server answers PING, also with "log in first".
async fn redis(target: &str) -> Result<(), String> {
    let mut stream = connect(target).await?;
    stream
        .write_all(b"PING\r\n")
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;
    let mut answer = [0u8; 1];
    stream
        .read_exact(&mut answer)
        .await
        .map_err(|_| "It closed the connection without answering like Redis.".to_string())?;
    if answer[0] == b'+' || answer[0] == b'-' {
        Ok(())
    } else {
        Err("It did not answer like a Redis server.".to_string())
    }
}

/// Ports where the connection is TLS from the start (SMTPS, IMAPS, POP3S).
const IMPLICIT_TLS_PORTS: [u16; 3] = [465, 993, 995];

/// Mail servers greet first: SMTP with "220", IMAP with "* OK", POP3 with
/// "+OK". On 465, 993 and 995 the greeting comes over TLS, and the
/// certificate must be valid. Nothing is sent and no password is needed.
async fn mail(target: &str, greeting: &str, kind: &str) -> Result<(), String> {
    let port = target
        .rsplit(':')
        .next()
        .and_then(|port| port.parse::<u16>().ok())
        .unwrap_or(0);
    let stream = connect(target).await?;
    let first = if IMPLICIT_TLS_PORTS.contains(&port) {
        let host = target
            .rsplit_once(':')
            .map(|(host, _)| host)
            .unwrap_or(target)
            .trim_matches(['[', ']']);
        let mut tls = tls_connect(host, stream).await?;
        read_line(&mut tls).await?
    } else {
        let mut stream = stream;
        read_line(&mut stream).await?
    };
    if first.starts_with(greeting) {
        Ok(())
    } else if first.is_empty() {
        Err(format!(
            "It closed the connection without greeting like {kind} server."
        ))
    } else {
        let shown: String = first.chars().take(80).collect();
        Err(format!("It did not greet like {kind} server: \"{shown}\"."))
    }
}

async fn tls_connect(
    host: &str,
    stream: TcpStream,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, String> {
    use std::sync::Arc;
    use tokio_rustls::rustls::pki_types::ServerName;
    use tokio_rustls::rustls::{ClientConfig, RootCertStore};
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS could not be set up: {e}."))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string())
        .map_err(|_| "The host name is not valid for TLS.".to_string())?;
    tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .map_err(|e| format!("The TLS connection failed: {e}."))
}

/// The first line the server sends, without the line ending.
async fn read_line<S: tokio::io::AsyncRead + Unpin>(stream: &mut S) -> Result<String, String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while line.len() < 512 {
        match stream.read(&mut byte).await {
            Ok(0) => break,
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => line.push(byte[0]),
            Err(e) => return Err(format!("The connection failed: {e}.")),
        }
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_string())
}

fn varint(mut value: u32, out: &mut Vec<u8>) {
    loop {
        if value & !0x7f == 0 {
            out.push(value as u8);
            return;
        }
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
}

async fn read_varint(stream: &mut TcpStream) -> Result<u32, String> {
    let mut value = 0u32;
    for position in 0..5 {
        let byte = stream
            .read_u8()
            .await
            .map_err(|_| "It closed the connection.".to_string())?;
        value |= ((byte & 0x7f) as u32) << (7 * position);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err("It sent an answer that is not a Minecraft status.".to_string())
}

/// Up when a Minecraft Java server answers the server list ping.
async fn minecraft(target: &str) -> Result<(), String> {
    let (host, port) = target.rsplit_once(':').unwrap_or((target, "25565"));
    let port: u16 = port.parse().unwrap_or(25565);
    let mut stream = connect(target).await?;

    let mut handshake = Vec::new();
    varint(0, &mut handshake);
    varint(767, &mut handshake);
    let host = host.trim_matches(['[', ']']);
    varint(host.len() as u32, &mut handshake);
    handshake.extend_from_slice(host.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    varint(1, &mut handshake);

    let mut packet = Vec::new();
    varint(handshake.len() as u32, &mut packet);
    packet.extend_from_slice(&handshake);
    packet.extend_from_slice(&[1, 0]);
    stream
        .write_all(&packet)
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;

    let _length = read_varint(&mut stream).await?;
    let id = read_varint(&mut stream).await?;
    let size = read_varint(&mut stream).await? as usize;
    if id != 0 || size == 0 || size > 1024 * 1024 {
        return Err("It sent an answer that is not a Minecraft status.".to_string());
    }
    let mut json = vec![0u8; size];
    stream
        .read_exact(&mut json)
        .await
        .map_err(|_| "It closed the connection before the status was complete.".to_string())?;
    let status: serde_json::Value = serde_json::from_slice(&json)
        .map_err(|_| "It sent a Minecraft status that could not be read.".to_string())?;
    if status.get("version").is_some() || status.get("players").is_some() {
        Ok(())
    } else {
        Err("It sent a Minecraft status without a version.".to_string())
    }
}

async fn udp_exchange(target: &str, request: &[u8]) -> Result<Vec<u8>, String> {
    let address = resolve(target).await?;
    let bind: SocketAddr = if address.is_ipv4() {
        "0.0.0.0:0".parse().unwrap()
    } else {
        "[::]:0".parse().unwrap()
    };
    let socket = UdpSocket::bind(bind)
        .await
        .map_err(|e| format!("Could not open a UDP socket: {e}."))?;
    socket
        .connect(address)
        .await
        .map_err(|e| format!("The connection failed: {e}."))?;
    socket
        .send(request)
        .await
        .map_err(|e| format!("Sending failed: {e}."))?;
    let mut buffer = vec![0u8; 2048];
    let size = socket.recv(&mut buffer).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::ConnectionReset => {
            "Nothing answered on this port.".to_string()
        }
        _ => format!("It did not answer: {e}."),
    })?;
    buffer.truncate(size);
    Ok(buffer)
}

const RAKNET_MAGIC: [u8; 16] = [
    0x00, 0xff, 0xff, 0x00, 0xfe, 0xfe, 0xfe, 0xfe, 0xfd, 0xfd, 0xfd, 0xfd, 0x12, 0x34, 0x56, 0x78,
];

/// Up when a Minecraft Bedrock server answers an unconnected ping.
async fn bedrock(target: &str) -> Result<(), String> {
    let mut request = vec![0x01];
    request.extend_from_slice(&(chrono::Utc::now().timestamp_millis()).to_be_bytes());
    request.extend_from_slice(&RAKNET_MAGIC);
    request.extend_from_slice(&rand::random::<u64>().to_be_bytes());
    let answer = udp_exchange(target, &request).await?;
    if answer.first() == Some(&0x1c) {
        Ok(())
    } else {
        Err("It did not answer like a Minecraft Bedrock server.".to_string())
    }
}

/// Up when a Source engine server (CS2, Rust, Garry's Mod and many more)
/// answers A2S_INFO, after the challenge newer servers ask for.
async fn source(target: &str) -> Result<(), String> {
    let mut query = vec![0xff, 0xff, 0xff, 0xff, 0x54];
    query.extend_from_slice(b"Source Engine Query\0");
    let mut answer = udp_exchange(target, &query).await?;
    if answer.len() >= 9 && answer[..4] == [0xff; 4] && answer[4] == 0x41 {
        let mut again = query.clone();
        again.extend_from_slice(&answer[5..9]);
        answer = udp_exchange(target, &again).await?;
    }
    let single = answer.len() >= 5 && answer[..4] == [0xff; 4] && answer[4] == 0x49;
    let split = answer.len() >= 4 && answer[..4] == [0xfe, 0xff, 0xff, 0xff];
    if single || split {
        Ok(())
    } else {
        Err("It did not answer like a Source game server.".to_string())
    }
}
