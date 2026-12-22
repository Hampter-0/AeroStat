//! Opens a page in the optional browser container, so a page that only works
//! after its scripts ran can be checked too. The container takes a
//! screenshot over HTTP, and refuses to when the page doesn't load.

use std::sync::OnceLock;
use std::time::Duration;

use super::address_guard;
use super::checker::CheckableService;

const DEFAULT_URL: &str = "http://browser:3000";
/// A page needs a moment to remove text that must not stay on it.
const SETTLE_MS: u32 = 2000;

/// One page at a time. A browser is heavy, and pages that load next to each
/// other would make each other look slow.
static TURN: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

pub async fn turn() -> Option<tokio::sync::SemaphorePermit<'static>> {
    TURN.acquire().await.ok()
}

fn base_url() -> String {
    std::env::var("BROWSER_URL")
        .ok()
        .map(|url| url.trim().trim_end_matches('/').to_string())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

/// A client of its own: the container has a private address, which the
/// client for checks may not be allowed to reach.
fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

/// JavaScript that becomes true once the page is as it should be. For a wrong
/// certificate or a blocked redirect the browser shows an error page of its
/// own, which counts as a page that loaded. Undefined makes that a failure.
fn page_is_right(keyword: Option<&str>, absent: bool) -> String {
    let mut right = "true".to_string();
    if let Some(keyword) = keyword {
        let word = serde_json::Value::from(keyword.to_lowercase());
        right = format!(
            "(document.title + ' ' + (document.body ? document.body.innerText : '')).toLowerCase().includes({word})"
        );
        if absent {
            right = format!("performance.now() > {SETTLE_MS} && !{right}");
        }
    }
    format!("location.protocol === 'chrome-error:' ? undefined : ({right})")
}

/// Up when the page loads without an error status and shows the keyword.
pub async fn run(service: &CheckableService, limit: Duration) -> Result<(), String> {
    address_guard::check_url(&service.url)?;
    let target =
        reqwest::Url::parse(&service.url).map_err(|_| "The address is not valid.".to_string())?;
    if let Some(host) = target.domain() {
        address_guard::resolve(host, target.port_or_known_default().unwrap_or(443)).await?;
    }

    let keyword = service.keyword.as_deref().filter(|word| !word.is_empty());
    let form = reqwest::multipart::Form::new()
        .text("url", service.url.clone())
        .text("width", "1280")
        .text("height", "800")
        .text("clip", "true")
        .text("format", "jpeg")
        .text("quality", "30")
        .text("optimizeForSpeed", "true")
        .text("failOnHttpStatusCodes", "[499,599]")
        .text(
            "waitForExpression",
            page_is_right(keyword, service.keyword_absent),
        );

    let base = base_url();
    let answer = client()
        .post(format!("{base}/forms/chromium/screenshot/url"))
        .multipart(form)
        .timeout(limit)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                slow_text(keyword, service.keyword_absent, limit)
            } else {
                format!("The browser is not reachable at {base}. Start it with: docker compose --profile browser up -d")
            }
        })?;
    let status = answer.status().as_u16();
    if status == 200 {
        return Ok(());
    }
    let text = answer.text().await.unwrap_or_default();
    Err(failure_text(status, text.trim(), || {
        slow_text(keyword, service.keyword_absent, limit)
    }))
}

fn slow_text(keyword: Option<&str>, absent: bool, limit: Duration) -> String {
    let seconds = limit.as_secs();
    match keyword {
        None => format!("The page did not finish loading within {seconds} seconds."),
        Some(word) if absent => {
            format!("The page did not load, or kept showing \"{word}\", for {seconds} seconds.")
        }
        Some(word) => {
            format!("The page did not load, or did not show \"{word}\", within {seconds} seconds.")
        }
    }
}

/// What the browser container says, in words for the panel.
fn failure_text(status: u16, text: &str, slow: impl Fn() -> String) -> String {
    if text.contains("returned an exception or undefined") {
        return "The browser showed an error instead of the page. The certificate is not valid, or the page redirects to an address that does not work or is blocked.".to_string();
    }
    if text.contains("does not resolve") {
        return "The host name could not be found.".to_string();
    }
    if let Some((_, code)) = text.split_once("status code from the main page: ") {
        let code: String = code.chars().take_while(char::is_ascii_digit).collect();
        return format!("The page answered with status {code}.");
    }
    if let Some(at) = text.find("ERR_") {
        let code: String = text[at..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        return match code.as_str() {
            "ERR_NAME_NOT_RESOLVED" => "The host name could not be found.".to_string(),
            // Also what the browser gets when nothing listens on the port.
            "ERR_CONNECTION_REFUSED" | "ERR_CONNECTION_RESET" => {
                "The connection was refused or broken off.".to_string()
            }
            code => format!("The browser could not open the page ({code})."),
        };
    }
    match status {
        403 => address_guard::BLOCKED_MESSAGE.to_string(),
        503 => slow(),
        _ => {
            let shown: String = text.chars().take(200).collect();
            format!("The browser could not open the page (status {status}): {shown}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_cannot_break_out_of_the_script() {
        let script = page_is_right(Some("\"); alert('x'); (\""), false);
        assert!(script.ends_with(r#".includes("\"); alert('x'); (\""))"#));
    }

    #[test]
    fn failures_in_words() {
        let words = |status, text| failure_text(status, text, || "slow".to_string());
        assert_eq!(
            words(
                409,
                "Invalid HTTP status code from the main page: 502: Bad Gateway"
            ),
            "The page answered with status 502."
        );
        assert_eq!(
            words(
                400,
                "Chromium returned net::ERR_CONNECTION_RESET: loading failed"
            ),
            "The connection was refused or broken off."
        );
        assert_eq!(words(503, ""), "slow");
        // The answer repeats the script, with the keyword in it.
        let echo =
            "The expression '...ERR_X...' (waitForExpression) returned an exception or undefined";
        assert!(words(400, echo).starts_with("The browser showed an error"));
    }
}
