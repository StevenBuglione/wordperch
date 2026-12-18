//! Passing a request to the Kotlin server unchanged, with its reply streamed back as it arrives.
//!
//! The request keeps its method, path, query, headers (`Host` and `Origin` included, which Kotlin's origin checks
//! read) and body; only hop-by-hop headers are dropped. Replies stream chunk by chunk, so NDJSON streams and their
//! pings arrive when Kotlin sends them. A WebSocket upgrade is passed on, and once both sides have switched
//! protocols the two connections are joined byte for byte.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::sync::watch;

/// The Kotlin server on its private loopback port.
#[derive(Debug, Clone)]
pub struct Upstream {
    client: Client<HttpConnector, Body>,
    authority: String,
    ready: watch::Receiver<bool>,
    /// The secret Kotlin's `POST /internal/invalidate` expects (`WORDPERCH_INTERNAL_SECRET`).
    secret: Option<Arc<str>>,
}

/// Headers that describe one connection, not the request (RFC 9110, section 7.6.1).
const HOP_BY_HOP: [HeaderName; 8] = [
    header::CONNECTION,
    HeaderName::from_static("keep-alive"),
    header::PROXY_AUTHENTICATE,
    header::PROXY_AUTHORIZATION,
    header::TE,
    header::TRAILER,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
];

impl Upstream {
    /// The Kotlin child listening on `127.0.0.1:{port}`, ready to answer whenever `ready` is true.
    pub fn new(port: u16, ready: watch::Receiver<bool>) -> Self {
        let mut connector = HttpConnector::new();
        connector.set_nodelay(true);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(64)
            .build(connector);
        Self {
            client,
            authority: format!("127.0.0.1:{port}"),
            ready,
            secret: None,
        }
    }

    /// Kotlin's `host:port`, for a connection of Rust's own to it (Talk's relay).
    pub(crate) fn authority(&self) -> &str {
        &self.authority
    }

    /// Waits up to a minute for Kotlin to answer, as a request does while it starts or restarts. Whether it did.
    pub(crate) async fn wait_ready(&self) -> bool {
        let mut ready = self.ready.clone();
        matches!(
            tokio::time::timeout(Duration::from_secs(60), ready.wait_for(|ready| *ready)).await,
            Ok(Ok(_))
        )
    }

    /// The same, able to call Kotlin's internal hooks with `secret`.
    #[must_use]
    pub fn with_internal_secret(mut self, secret: &str) -> Self {
        self.secret = Some(secret.into());
        self
    }

    /// The secret Kotlin's internal calls carry, both ways.
    pub(crate) fn internal_secret(&self) -> Option<&str> {
        self.secret.as_deref()
    }

    /// Asks Kotlin to drop memory another process's write made stale (`POST /internal/invalidate`), trying a few
    /// times. Whether Kotlin confirmed it.
    pub(crate) async fn invalidate(&self, body: &serde_json::Value) -> bool {
        let Some(secret) = &self.secret else { return false };
        let Ok(uri) = format!("http://{}/internal/invalidate", self.authority).parse::<Uri>() else {
            return false;
        };
        for attempt in 0..3_u32 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(100 * u64::from(attempt))).await;
            }
            let Ok(request) = Request::post(uri.clone())
                .header("x-wordperch-internal", secret.as_ref())
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
            else {
                return false;
            };
            if let Ok(Ok(response)) = tokio::time::timeout(Duration::from_secs(10), self.client.request(request)).await
                && response.status() == StatusCode::NO_CONTENT
            {
                return true;
            }
        }
        tracing::warn!(%body, "Kotlin didn't confirm an invalidation");
        false
    }

    /// Kotlin's readiness: true while it answers, false while it starts or restarts.
    pub(crate) fn ready_signal(&self) -> watch::Receiver<bool> {
        self.ready.clone()
    }

    /// Whether Kotlin serves a library now, from its own `GET {base}/api/v2/capabilities`, or `None` if it didn't
    /// answer that.
    pub(crate) async fn library_configured(&self, base: &str) -> Option<bool> {
        let uri: Uri = format!("http://{}{base}/api/v2/capabilities", self.authority)
            .parse()
            .ok()?;
        let request = Request::get(uri).body(Body::empty()).ok()?;
        let response = tokio::time::timeout(Duration::from_secs(10), self.client.request(request))
            .await
            .ok()?
            .ok()?;
        if response.status() != StatusCode::OK {
            return None;
        }
        let body = tokio::time::timeout(
            Duration::from_secs(10),
            http_body_util::BodyExt::collect(response.into_body()),
        )
        .await
        .ok()?
        .ok()?
        .to_bytes();
        serde_json::from_slice::<serde_json::Value>(&body)
            .ok()?
            .get("libraryConfigured")?
            .as_bool()
    }

    /// Sends the request to Kotlin and returns its reply.
    pub async fn forward(&self, mut request: Request) -> Response {
        // While Kotlin starts or restarts, a request waits for it rather than failing.
        if !self.wait_ready().await {
            return unavailable();
        }
        let upgrade = wants_upgrade(request.headers());
        let downstream = upgrade.then(|| hyper::upgrade::on(&mut request));
        let target = request.uri().path_and_query().map_or("/", |p| p.as_str());
        let Ok(uri) = format!("http://{}{target}", self.authority).parse::<Uri>() else {
            return unavailable();
        };
        *request.uri_mut() = uri;
        strip(request.headers_mut(), upgrade);
        let mut response = match self.client.request(request).await {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(%error, "the Kotlin server did not answer");
                return unavailable();
            }
        };
        if response.status() == StatusCode::SWITCHING_PROTOCOLS
            && let Some(downstream) = downstream
        {
            let upstream = hyper::upgrade::on(&mut response);
            tokio::spawn(async move {
                match tokio::join!(downstream, upstream) {
                    (Ok(client), Ok(server)) => {
                        let (mut client, mut server) = (TokioIo::new(client), TokioIo::new(server));
                        let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                    }
                    (Err(error), _) | (_, Err(error)) => tracing::warn!(%error, "a WebSocket upgrade failed"),
                }
            });
            return response.map(|_| Body::empty());
        }
        strip(response.headers_mut(), false);
        response.map(Body::new)
    }
}

fn wants_upgrade(headers: &HeaderMap) -> bool {
    headers.contains_key(header::UPGRADE)
        && headers
            .get_all(header::CONNECTION)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
}

/// Drops hop-by-hop headers, and those the `Connection` header names. An upgrade keeps what it needs.
fn strip(headers: &mut HeaderMap, upgrade: bool) {
    let named: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|token| HeaderName::from_bytes(token.trim().as_bytes()).ok())
        .collect();
    let upgrade_to = headers.get(header::UPGRADE).cloned();
    for name in HOP_BY_HOP.iter().chain(&named) {
        headers.remove(name);
    }
    if upgrade && let Some(protocol) = upgrade_to {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, protocol);
    }
}

/// Kotlin isn't answering: it is starting, stopping or has failed.
pub(crate) fn unavailable() -> Response {
    let mut response = (StatusCode::SERVICE_UNAVAILABLE, r#"{"code":"server_unavailable"}"#).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_end_to_end_headers_only() {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONNECTION, HeaderValue::from_static("keep-alive, x-private"));
        headers.insert(HeaderName::from_static("x-private"), HeaderValue::from_static("1"));
        headers.insert(header::TE, HeaderValue::from_static("trailers"));
        headers.insert(header::ORIGIN, HeaderValue::from_static("https://reader.example"));
        headers.insert(header::HOST, HeaderValue::from_static("reader.example"));
        strip(&mut headers, false);
        assert_eq!(headers.len(), 2);
        assert!(headers.contains_key(header::ORIGIN) && headers.contains_key(header::HOST));
    }

    #[test]
    fn an_upgrade_keeps_its_protocol() {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        assert!(wants_upgrade(&headers));
        strip(&mut headers, true);
        assert_eq!(headers[header::UPGRADE], "websocket");
        assert_eq!(headers[header::CONNECTION], "upgrade");
    }
}
