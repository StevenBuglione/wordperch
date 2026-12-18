//! `wordperch relay` (M10, #270): the iPhone and iPad relay, a port of Kotlin's `push/Relay.kt`.
//!
//! An owner with an Apple developer account runs it beside WordPerch. WordPerch posts `{"token","collapse"}` to
//! `/v1/wake` with the shared secret, and the relay sends a silent APNs wake-up ([`wordperch_notify::apns`]). It reads
//! only its own `WORDPERCH_RELAY_*` settings and opens no database.
//!
//! The service is served by hyper directly, so its replies are Ktor's byte for byte: title-case headers, no `Date`,
//! `Content-Length: 0` on an empty reply (none on `HEAD`), and `Connection: close` when the request asked for it.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use http_body_util::BodyExt as _;
use hyper::body::{Bytes, Frame, Incoming};
use hyper::header::{CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use wordperch_domain::kotlin;
use wordperch_notify::apns::{self, Apns, Outcome};

/// What the relay serves with.
struct Relay {
    apns: Apns,
    secret: String,
}

/// `wordperch relay`: serves until the process is stopped. A relay that can't start fails as Kotlin's command does:
/// its message on standard error and exit status 1.
#[expect(clippy::print_stderr, reason = "the command's error, as Kotlin prints it")]
pub(crate) fn command() -> ! {
    let served = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())
        .and_then(|runtime| runtime.block_on(run(&|name| std::env::var(name).ok())));
    if let Err(message) = served {
        eprintln!("WordPerch could not start or run the command: {message}");
        std::process::exit(1);
    }
    std::process::exit(0)
}

async fn run(var: &(dyn Fn(&str) -> Option<String> + Sync)) -> Result<(), String> {
    let (relay, host, port) = settings(var)?;
    let address = resolve(&host, port).await?;
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| bind_error(&e))?;
    tracing::info!(%address, "the relay is listening");
    serve(listener, Arc::new(relay)).await;
    Ok(())
}

/// The settings in the order `runRelay` reads them, with its messages: the key file and the key, its ID, the team,
/// the topic and service, the secret, then the address.
fn settings(var: &(dyn Fn(&str) -> Option<String> + Sync)) -> Result<(Relay, String, u16), String> {
    let need = |name: &str| {
        var(name)
            .filter(|v| !kotlin::is_blank(v))
            .ok_or_else(|| format!("Set {name} for the relay."))
    };
    let key = apns::read_key(std::path::Path::new(&need("WORDPERCH_RELAY_APNS_KEY_FILE")?))?;
    let key_id = need("WORDPERCH_RELAY_APNS_KEY_ID")?;
    let team_id = need("WORDPERCH_RELAY_APNS_TEAM_ID")?;
    let topic = var("WORDPERCH_RELAY_APNS_TOPIC").filter(|v| !kotlin::is_blank(v));
    let base = service(var)?;
    let apns = Apns::new(key, &key_id, &team_id, topic.as_deref().unwrap_or(apns::TOPIC), &base)?;
    let secret = need("WORDPERCH_RELAY_SECRET")?;
    if kotlin::utf16_len(&secret) < 32 {
        return Err("WORDPERCH_RELAY_SECRET must be at least 32 characters.".into());
    }
    let host = var("WORDPERCH_RELAY_BIND_ADDRESS").unwrap_or_else(|| "127.0.0.1".into());
    let port = var("WORDPERCH_RELAY_PORT").unwrap_or_else(|| "8786".into());
    let port = java_int(&port).ok_or_else(|| format!("For input string: \"{port}\""))?;
    let port = u16::try_from(port).map_err(|_| format!("port out of range:{port}"))?;
    Ok((Relay { apns, secret }, host, port))
}

/// Apple's service, or its sandbox for development builds. `WORDPERCH_RELAY_APNS_BASE` is for tests only (Rust's
/// alone; Kotlin has no such setting): a stand-in on this machine, over plain HTTP/2.
fn service(var: &(dyn Fn(&str) -> Option<String> + Sync)) -> Result<String, String> {
    if let Some(base) = var("WORDPERCH_RELAY_APNS_BASE").filter(|v| !v.is_empty()) {
        let rest = base.strip_prefix("http://").unwrap_or_default();
        let host = rest.split(['/', ':']).next().unwrap_or_default();
        if !matches!(host, "127.0.0.1" | "localhost") || !base.ends_with('/') {
            return Err("WORDPERCH_RELAY_APNS_BASE is for tests: http://127.0.0.1:<port>/ only.".into());
        }
        return Ok(base);
    }
    let sandbox = var("WORDPERCH_RELAY_APNS_SANDBOX").as_deref() == Some("true");
    Ok(if sandbox { apns::SANDBOX } else { apns::PRODUCTION }.to_owned())
}

/// `Integer.parseInt` of ASCII text: an optional sign, then decimal digits, within 32 bits.
fn java_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.strip_prefix('+').unwrap_or(text).parse().ok()
}

/// The first address of `host`, IPv4 first as Java prefers. Netty's message for a name that doesn't resolve is
/// `null`.
async fn resolve(host: &str, port: u16) -> Result<SocketAddr, String> {
    let host = if host.is_empty() { "127.0.0.1" } else { host };
    let found: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| "null".to_owned())?
        .collect();
    found
        .iter()
        .find(|a| a.is_ipv4())
        .or_else(|| found.first())
        .copied()
        .ok_or_else(|| "null".to_owned())
}

fn bind_error(error: &std::io::Error) -> String {
    apns::system_text(error)
}

/// Serves HTTP/1.1 connections, each on a task of its own, until the process ends.
async fn serve(listener: tokio::net::TcpListener, relay: Arc<Relay>) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let relay = Arc::clone(&relay);
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |request| answer(Arc::clone(&relay), request));
            let _ = hyper::server::conn::http1::Builder::new()
                .title_case_headers(true)
                .auto_date_header(false)
                .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                .await;
        });
    }
}

/// A reply as Ktor writes it: `Content-Length` (left out on `HEAD`), `Content-Type` for a body, then `Connection:
/// close` when the request asked for it.
async fn answer(relay: Arc<Relay>, request: Request<Incoming>) -> Result<Response<Written>, Infallible> {
    let head = request.method() == Method::HEAD;
    let close = request
        .headers()
        .get_all(CONNECTION)
        .iter()
        .any(|v| v.as_bytes().eq_ignore_ascii_case(b"close"));
    let (status, text) = match route(request.method(), request.uri().path()) {
        Some(true) => wake(&relay, request).await,
        Some(false) => (StatusCode::METHOD_NOT_ALLOWED, None),
        None => (StatusCode::NOT_FOUND, None),
    };
    let body = text.as_deref().unwrap_or_default().to_owned();
    let mut response = Response::new(Written(Some(Bytes::from(if head {
        String::new()
    } else {
        body.clone()
    }))));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    if !head {
        headers.insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    }
    if text.is_some() {
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=UTF-8"));
    }
    if close {
        headers.insert(CONNECTION, HeaderValue::from_static("close"));
    }
    Ok(response)
}

/// A reply's body whose length hyper takes from the `Content-Length` header written before it. A body of known
/// length would have hyper write that header itself, after the others, where Ktor writes it first.
#[derive(Debug)]
struct Written(Option<Bytes>);

impl hyper::body::Body for Written {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        std::task::Poll::Ready(self.0.take().filter(|b| !b.is_empty()).map(|b| Ok(Frame::data(b))))
    }
}

/// `Some(true)` for `POST /v1/wake`, `Some(false)` for another method there (405), `None` elsewhere (404). As Ktor
/// matches: empty segments are skipped, but a trailing slash is a path of its own, and each segment is
/// percent-decoded (`w%61ke` is `wake`, `wake%2F` isn't).
fn route(method: &Method, path: &str) -> Option<bool> {
    if path.len() > 1 && path.ends_with('/') {
        return None;
    }
    let segments: Vec<Option<Vec<u8>>> = path.split('/').filter(|s| !s.is_empty()).map(decode).collect();
    let wake = [Some(b"v1".to_vec()), Some(b"wake".to_vec())];
    (segments == wake).then(|| method == Method::POST)
}

/// A percent-decoded path segment, `None` where an escape isn't two hex digits.
fn decode(segment: &str) -> Option<Vec<u8>> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    Some(out)
}

/// `relayRoutes`: the secret, the body, the token and the collapse ID, then APNs.
async fn wake(relay: &Relay, request: Request<Incoming>) -> (StatusCode, Option<String>) {
    // Ktor reads a header's octets as ISO-8859-1; Kotlin compares the UTF-8 of what follows `Bearer `.
    let given: String = request
        .headers()
        .get(hyper::header::AUTHORIZATION)
        .map_or_else(String::new, |v| v.as_bytes().iter().map(|&b| char::from(b)).collect());
    let given = given.strip_prefix("Bearer ").unwrap_or(&given);
    if !wordperch_crypto::tokens::same(given.as_bytes(), relay.secret.as_bytes()) {
        return (StatusCode::UNAUTHORIZED, None);
    }
    let bytes = request
        .into_body()
        .collect()
        .await
        .map_or_else(|_| Bytes::new(), http_body_util::Collected::to_bytes);
    let text = String::from_utf8_lossy(&bytes);
    let body = serde_json::from_str::<std::collections::HashMap<String, Box<serde_json::value::RawValue>>>(
        &kotlin::take(&text, 2_000),
    )
    .ok();
    let field = |name: &str| primitive(body.as_ref().and_then(|b| b.get(name)).map(|v| v.get()));
    let (device, collapse) = match (field("token"), field("collapse")) {
        (Err(class), _) | (Ok(_), Err(class)) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Some(not_primitive(class)));
        }
        (Ok(device), Ok(collapse)) => (device, collapse),
    };
    let Some(device) = device.filter(|d| apns::device_token(d)) else {
        return (StatusCode::BAD_REQUEST, None);
    };
    let collapse = collapse
        .filter(|c| (1..=64).contains(&kotlin::utf16_len(c)))
        .unwrap_or_else(|| "wordperch".into());
    match relay.apns.wake(&device, &collapse).await {
        Outcome::Sent => (StatusCode::ACCEPTED, None),
        Outcome::Gone => (StatusCode::GONE, None),
        Outcome::Retry => (StatusCode::BAD_GATEWAY, None),
    }
}

/// kotlinx's `jsonPrimitive.content` of a member: a string's text, a literal as written (`null` included), or the
/// class of an object or array, whose `jsonPrimitive` throws.
fn primitive(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(raw) = raw.map(str::trim) else {
        return Ok(None);
    };
    match raw.as_bytes().first() {
        Some(b'{') => Err("JsonObject"),
        Some(b'[') => Err("JsonArray"),
        Some(b'"') => Ok(serde_json::from_str::<String>(raw).ok()),
        _ => Ok(Some(raw.to_owned())),
    }
}

/// Ktor's answer to the exception: its message as plain text.
fn not_primitive(class: &str) -> String {
    format!("Element class kotlinx.serialization.json.{class} is not a JsonPrimitive")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_read_as_integer_parse_int_reads_them() {
        assert_eq!(java_int("8786"), Some(8786));
        assert_eq!(java_int("+80"), Some(80));
        assert_eq!(java_int("-1"), Some(-1));
        for bad in ["", "+", "abc", " 8786", "2147483648", "8786 "] {
            assert_eq!(java_int(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_post_v1_wake_is_a_route() {
        assert_eq!(route(&Method::POST, "/v1/wake"), Some(true));
        assert_eq!(route(&Method::POST, "//v1//wake"), Some(true));
        assert_eq!(route(&Method::GET, "/v1/wake"), Some(false));
        assert_eq!(route(&Method::POST, "/v1/wake/"), None);
        assert_eq!(route(&Method::GET, "/v1/w%61ke"), Some(false));
        assert_eq!(route(&Method::GET, "/v1/wake%2F"), None);
        assert_eq!(route(&Method::GET, "/v1/wake/x"), None);
        assert_eq!(route(&Method::POST, "/v1/wak%6"), None);
        assert_eq!(route(&Method::POST, "/V1/wake"), None);
        assert_eq!(route(&Method::GET, "/"), None);
    }

    #[test]
    fn members_read_as_kotlinx_primitives() {
        assert_eq!(primitive(None), Ok(None));
        assert_eq!(primitive(Some(r#""a\"b""#)), Ok(Some("a\"b".into())));
        assert_eq!(primitive(Some("null")), Ok(Some("null".into())));
        assert_eq!(primitive(Some("1.0E5")), Ok(Some("1.0E5".into())));
        assert_eq!(primitive(Some("{}")), Err("JsonObject"));
        assert_eq!(primitive(Some("[1]")), Err("JsonArray"));
    }

    #[test]
    fn a_test_service_must_be_on_this_machine() {
        let base = |value: &'static str| {
            service(&move |name: &str| (name == "WORDPERCH_RELAY_APNS_BASE").then(|| value.to_owned()))
        };
        assert_eq!(base("http://127.0.0.1:9/").unwrap(), "http://127.0.0.1:9/");
        for refused in [
            "https://api.push.apple.com/",
            "http://10.0.0.1:9/",
            "http://127.0.0.1:9",
            "http://127.0.0.1.example/",
        ] {
            assert!(base(refused).is_err(), "{refused}");
        }
        assert_eq!(base("").unwrap(), apns::PRODUCTION);
        let sandbox = service(&|name: &str| (name == "WORDPERCH_RELAY_APNS_SANDBOX").then(|| "true".to_owned()));
        assert_eq!(sandbox.unwrap(), apns::SANDBOX);
    }
}
