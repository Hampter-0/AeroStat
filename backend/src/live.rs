//! Live updates for open pages. Checks and changes are published here, and
//! `/api/live` and `/api/manage/live` stream them to browsers as Server-Sent
//! Events through the frontend, so pages refresh as soon as something
//! happens instead of polling.

use std::convert::Infallible;
use std::sync::OnceLock;
use std::time::Duration;

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::Response;
use chrono::{DateTime, Utc};
use futures_util::stream::Stream;
use serde_json::json;
use tokio::sync::broadcast;

use crate::auth::CurrentUser;

#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    /// A check finished. `on_page` is false for services hidden from the
    /// status page, which visitors don't hear about.
    Check {
        service_id: String,
        on_page: bool,
        at: DateTime<Utc>,
    },
    /// Something visitors can see changed: a status, an incident,
    /// maintenance, a setting.
    Status,
}

/// Events waiting for a slow browser. One that falls further behind gets a
/// single `status` event, which makes it reload everything.
const BUFFER: usize = 256;

/// A stream ends after this long and the browser opens a new one, so a
/// panel stream never outlives a session by much.
const MAX_STREAM: Duration = Duration::from_secs(30 * 60);

/// Comment lines every so often keep proxies from closing a quiet stream.
const KEEP_ALIVE: Duration = Duration::from_secs(15);

fn channel() -> &'static broadcast::Sender<Live> {
    static CHANNEL: OnceLock<broadcast::Sender<Live>> = OnceLock::new();
    CHANNEL.get_or_init(|| broadcast::channel(BUFFER).0)
}

/// Sends an event to every open page. Nothing happens when none is open.
pub fn publish(event: Live) {
    let _ = channel().send(event);
}

/// What a stream sends for an event, or None when it is not for this
/// audience. Visitors only get a check's time, never which service it was.
fn to_event(live: &Live, panel: bool) -> Option<Event> {
    match live {
        Live::Status => Some(Event::default().event("status").data("{}")),
        Live::Check {
            service_id,
            on_page,
            at,
        } => {
            if panel {
                let data = json!({ "service": service_id, "at": at });
                Some(Event::default().event("check").data(data.to_string()))
            } else if *on_page {
                let data = json!({ "at": at });
                Some(Event::default().event("check").data(data.to_string()))
            } else {
                None
            }
        }
    }
}

fn stream(panel: bool) -> impl Stream<Item = Result<Event, Infallible>> {
    let receiver = channel().subscribe();
    let deadline = tokio::time::Instant::now() + MAX_STREAM;
    futures_util::stream::unfold(receiver, move |mut receiver| async move {
        loop {
            let live = match tokio::time::timeout_at(deadline, receiver.recv()).await {
                Err(_) | Ok(Err(broadcast::error::RecvError::Closed)) => return None,
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => Live::Status,
                Ok(Ok(live)) => live,
            };
            if let Some(event) = to_event(&live, panel) {
                return Some((Ok(event), receiver));
            }
        }
    })
}

/// `GET /api/live`: the status page's stream.
pub async fn public() -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    Sse::new(stream(false)).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

/// `GET /api/manage/live`: the panel's stream, with every check.
pub async fn panel(_user: CurrentUser) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    Sse::new(stream(true)).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

/// Middleware for the panel API: after a change has gone through, the
/// cached settings are dropped and open pages are told to refresh.
pub async fn after_change(request: Request, next: Next) -> Response {
    let changes = !matches!(*request.method(), Method::GET | Method::HEAD);
    let response = next.run(request).await;
    if changes {
        crate::site_settings::forget();
        if response.status().is_success() {
            publish(Live::Status);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(on_page: bool) -> Live {
        Live::Check {
            service_id: "website".into(),
            on_page,
            at: Utc::now(),
        }
    }

    #[test]
    fn visitors_only_hear_about_their_services() {
        assert!(to_event(&check(true), false).is_some());
        assert!(to_event(&check(false), false).is_none());
        assert!(to_event(&check(false), true).is_some());
        assert!(to_event(&Live::Status, false).is_some());
    }

    #[tokio::test]
    async fn published_events_reach_subscribers() {
        let mut receiver = channel().subscribe();
        publish(Live::Status);
        assert_eq!(receiver.recv().await.unwrap(), Live::Status);
    }
}
