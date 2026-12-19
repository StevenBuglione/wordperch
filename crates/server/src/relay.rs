use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use http_body_util::BodyExt as _;
use hyper::body::{Bytes, Frame, Incoming};
use hyper::header::{CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use wordperch_core::utf16;
use wordperch_notify::apns::{self, Apns, Outcome};

struct Relay {
    apns: Apns,
    secret: String,
}

#[expect(clippy::print_stderr, reason = "the command's error goes to standard error")]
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

fn settings(var: &(dyn Fn(&str) -> Option<String> + Sync)) -> Result<(Relay, String, u16), String> {
    let need = |name: &str| {
        var(name)
            .filter(|v| !utf16::is_blank(v))
            .ok_or_else(|| format!("Set {name} for the relay."))
    };
    let key = apns::read_key(std::path::Path::new(&need("WORDPERCH_RELAY_APNS_KEY_FILE")?))?;
    let key_id = need("WORDPERCH_RELAY_APNS_KEY_ID")?;
    let team_id = need("WORDPERCH_RELAY_APNS_TEAM_ID")?;
    let topic = var("WORDPERCH_RELAY_APNS_TOPIC").filter(|v| !utf16::is_blank(v));
    let base = service(var)?;
    let apns = Apns::new(key, &key_id, &team_id, topic.as_deref().unwrap_or(apns::TOPIC), &base)?;
    let secret = need("WORDPERCH_RELAY_SECRET")?;
    if utf16::utf16_len(&secret) < 32 {
        return Err("WORDPERCH_RELAY_SECRET must be at least 32 characters.".into());
    }
    let host = var("WORDPERCH_RELAY_BIND_ADDRESS").unwrap_or_else(|| "127.0.0.1".into());
    let port = var("WORDPERCH_RELAY_PORT").unwrap_or_else(|| "8786".into());
    let port = java_int(&port).ok_or_else(|| format!("For input string: \"{port}\""))?;
    let port = u16::try_from(port).map_err(|_| format!("port out of range:{port}"))?;
    Ok((Relay { apns, secret }, host, port))
}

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

fn java_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.strip_prefix('+').unwrap_or(text).parse().ok()
}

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

async fn serve(listener: tokio::net::TcpListener, relay: Arc<Relay>) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let relay = Arc::clone(&relay);
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |request| answer(Arc::clone(&relay), request));
            drop(
                hyper::server::conn::http1::Builder::new()
                    .title_case_headers(true)
                    .auto_date_header(false)
                    .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                    .await,
            );
        });
    }
}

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

fn route(method: &Method, path: &str) -> Option<bool> {
    if path.len() > 1 && path.ends_with('/') {
        return None;
    }
    let segments: Vec<Option<Vec<u8>>> = path.split('/').filter(|s| !s.is_empty()).map(decode).collect();
    let wake = [Some(b"v1".to_vec()), Some(b"wake".to_vec())];
    (segments == wake).then(|| method == Method::POST)
}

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

async fn wake(relay: &Relay, request: Request<Incoming>) -> (StatusCode, Option<String>) {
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
        &utf16::take(&text, 2_000),
    )
    .ok();
    let field = |name: &str| primitive(body.as_ref().and_then(|b| b.get(name)).map(|v| v.get()));
    let (device, collapse) = match (field("token"), field("collapse")) {
        (Err(kind), _) | (Ok(_), Err(kind)) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Some(not_primitive(kind)));
        }
        (Ok(device), Ok(collapse)) => (device, collapse),
    };
    let Some(device) = device.filter(|d| apns::device_token(d)) else {
        return (StatusCode::BAD_REQUEST, None);
    };
    let collapse = collapse
        .filter(|c| (1..=64).contains(&utf16::utf16_len(c)))
        .unwrap_or_else(|| "wordperch".into());
    match relay.apns.wake(&device, &collapse).await {
        Outcome::Sent => (StatusCode::ACCEPTED, None),
        Outcome::Gone => (StatusCode::GONE, None),
        Outcome::Retry => (StatusCode::BAD_GATEWAY, None),
    }
}

fn primitive(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(raw) = raw.map(str::trim) else {
        return Ok(None);
    };
    match raw.as_bytes().first() {
        Some(b'{') => Err("object"),
        Some(b'[') => Err("array"),
        Some(b'"') => Ok(serde_json::from_str::<String>(raw).ok()),
        _ => Ok(Some(raw.to_owned())),
    }
}

fn not_primitive(kind: &str) -> String {
    format!("Expected a JSON primitive, found an {kind}")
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
    fn members_read_as_json_primitives() {
        assert_eq!(primitive(None), Ok(None));
        assert_eq!(primitive(Some(r#""a\"b""#)), Ok(Some("a\"b".into())));
        assert_eq!(primitive(Some("null")), Ok(Some("null".into())));
        assert_eq!(primitive(Some("1.0E5")), Ok(Some("1.0E5".into())));
        assert_eq!(primitive(Some("{}")), Err("object"));
        assert_eq!(primitive(Some("[1]")), Err("array"));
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
