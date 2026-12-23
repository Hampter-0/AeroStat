//! Keeps checks away from addresses they must never reach. Cloud metadata
//! services (169.254.169.254 and friends) hand out secret keys on most cloud
//! servers, so a check is never allowed to read them. Private addresses, like
//! 192.168.x.x or localhost, are allowed by default, since checking your own
//! network is what many people use AeroStatus for. The Monitoring setting
//! "Block private addresses" turns that off.
//!
//! The check runs on the resolved address, for every connection, so a host
//! name that points at a blocked address or a redirect to one is caught too.

use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};

static BLOCK_PRIVATE: AtomicBool = AtomicBool::new(false);

pub const BLOCKED_MESSAGE: &str = "This address is blocked for checks.";

pub fn set_block_private(block: bool) {
    BLOCK_PRIVATE.store(block, Ordering::Relaxed);
}

fn is_metadata(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4 == Ipv4Addr::new(169, 254, 169, 254)
                || v4 == Ipv4Addr::new(169, 254, 170, 2)
                || v4 == Ipv4Addr::new(100, 100, 100, 200)
        }
        IpAddr::V6(v6) => {
            v6 == Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254)
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_metadata(IpAddr::V4(v4)))
        }
    }
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || (v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_private(IpAddr::V4(v4)))
        }
    }
}

/// Whether a check may connect to this address.
pub fn allowed(ip: IpAddr) -> bool {
    if is_metadata(ip) {
        return false;
    }
    !(BLOCK_PRIVATE.load(Ordering::Relaxed) && is_private(ip))
}

/// Refuses a URL whose host is a blocked IP address. Host names are checked
/// when they are resolved.
pub fn check_url(url: &str) -> Result<(), String> {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return Ok(());
    };
    let host = parsed.host_str().unwrap_or_default();
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(ip) if !allowed(ip) => Err(BLOCKED_MESSAGE.to_string()),
        _ => Ok(()),
    }
}

/// Resolves a host name and keeps only the addresses a check may reach.
pub async fn resolve(host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| "The host name could not be found.".to_string())?
        .collect();
    keep_allowed(addresses)
}

/// Like `resolve`, for a "host:port" target.
pub async fn resolve_target(target: &str) -> Result<Vec<SocketAddr>, String> {
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host(target)
        .await
        .map_err(|_| "The host name could not be found.".to_string())?
        .collect();
    keep_allowed(addresses)
}

fn keep_allowed(addresses: Vec<SocketAddr>) -> Result<Vec<SocketAddr>, String> {
    if addresses.is_empty() {
        return Err("The host name could not be found.".to_string());
    }
    let kept: Vec<SocketAddr> = addresses
        .into_iter()
        .filter(|address| allowed(address.ip()))
        .collect();
    if kept.is_empty() {
        return Err(BLOCKED_MESSAGE.to_string());
    }
    Ok(kept)
}

/// The DNS step of the HTTP client, so every request and every redirect only
/// reaches allowed addresses.
pub struct GuardedResolver;

impl reqwest::dns::Resolve for GuardedResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        let future: Pin<Box<dyn Future<Output = _> + Send>> = Box::pin(async move {
            match resolve(&host, 0).await {
                Ok(addresses) => Ok(Box::new(addresses.into_iter()) as reqwest::dns::Addrs),
                Err(message) => Err(message.into()),
            }
        });
        future
    }
}

/// Why a check failed after following its maximum number of redirects.
pub const TOO_MANY_REDIRECTS: &str =
    "It redirected more often than allowed. Raise Follow redirects, or check the address.";

/// How many redirects a check follows unless the service says otherwise.
pub const DEFAULT_REDIRECTS: usize = 10;

/// Follows up to `max` redirects, but never to a blocked IP address. With 0
/// the redirect itself is the answer, so its status code can be expected.
pub fn redirect_policy(max: usize) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if max == 0 {
            return attempt.stop();
        }
        if attempt.previous().len() >= max {
            return attempt.error(TOO_MANY_REDIRECTS);
        }
        if check_url(attempt.url().as_str()).is_err() {
            return attempt.error(BLOCKED_MESSAGE);
        }
        attempt.follow()
    })
}

/// The HTTP client for checks, with the address guard in place. Every check
/// opens a new connection, so the guard sees each one and the response time
/// includes connecting, like for a real visitor.
pub fn http_client(user_agent: &str) -> reqwest::Result<reqwest::Client> {
    http_client_with(user_agent, ClientOptions::default())
}

/// A service's own choices for the HTTP client of its checks.
pub struct ClientOptions {
    pub ignore_tls: bool,
    pub max_redirects: usize,
    /// Like http://proxy:3128 or socks5://proxy:1080.
    pub proxy: Option<String>,
    /// A client certificate and key for mTLS.
    pub identity: Option<reqwest::Identity>,
    /// WebSocket handshakes only work over HTTP/1.1.
    pub http1_only: bool,
}

impl Default for ClientOptions {
    fn default() -> Self {
        ClientOptions {
            ignore_tls: false,
            max_redirects: DEFAULT_REDIRECTS,
            proxy: None,
            identity: None,
            http1_only: false,
        }
    }
}

/// The same client with a service's own options. A proxy host goes through
/// the guarded resolver too.
pub fn http_client_with(
    user_agent: &str,
    options: ClientOptions,
) -> reqwest::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(user_agent)
        .pool_max_idle_per_host(0)
        .dns_resolver(std::sync::Arc::new(GuardedResolver))
        .redirect(redirect_policy(options.max_redirects))
        .danger_accept_invalid_certs(options.ignore_tls);
    if let Some(proxy) = options.proxy {
        builder = builder.proxy(reqwest::Proxy::all(proxy)?);
    }
    if let Some(identity) = options.identity {
        builder = builder.identity(identity);
    }
    if options.http1_only {
        builder = builder.http1_only();
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_metadata_always() {
        set_block_private(false);
        assert!(!allowed("169.254.169.254".parse().unwrap()));
        assert!(!allowed("fd00:ec2::254".parse().unwrap()));
        assert!(allowed("192.168.1.10".parse().unwrap()));
        assert!(allowed("1.1.1.1".parse().unwrap()));
        assert!(check_url("http://169.254.169.254/latest/meta-data/").is_err());
        assert!(check_url("https://example.com").is_ok());
    }

    #[test]
    fn private_check() {
        assert!(is_private("10.0.0.1".parse().unwrap()));
        assert!(is_private("127.0.0.1".parse().unwrap()));
        assert!(is_private("::1".parse().unwrap()));
        assert!(is_private("fd12::1".parse().unwrap()));
        assert!(!is_private("8.8.8.8".parse().unwrap()));
    }
}
