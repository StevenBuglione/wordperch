//! Outbound HTTP for plugins: the host's rules, checked before anything is sent, and the [`PluginHttp`] seam that sends.
//!
//! The rules are Kotlin's `PluginContextImpl.http`: https only (plain http to 127.0.0.1 or localhost only when a test
//! built the host so), no credentials in the address, the host must match one of the plugin's `network:<host>` grants
//! (`*.example.org` matches any subdomain), at most 1 MiB sent and 4 MiB received, a 10 s connect and 30 s request
//! limit, no redirects, and `User-Agent: WordPerch-plugin/<id>`. [`Reqwest`] sends in production; tests give the host
//! a [`Recorded`] responder, so no test reaches the network.

use std::collections::HashMap;
use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::manifest::{NETWORK_PREFIX, length};

/// At most this much is sent (Kotlin's `MAX_SENT`, counted in characters).
pub const MAX_SENT: usize = 1024 * 1024;
/// At most this much is received.
pub const MAX_BODY: usize = 4 * 1024 * 1024;
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Headers the server sets itself, which a plugin may not.
const RESERVED: &[&str] = &[
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "expect",
    "upgrade",
    "user-agent",
];

/// A request the rules allowed, as it will be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbound {
    pub method: Method,
    pub url: String,
    /// In order: the plugin's headers, then `Content-Type` for a POST, then `User-Agent`.
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
}

/// An answer: its status, body (at most [`MAX_BODY`] bytes) and headers as received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    pub headers: Vec<(String, Vec<String>)>,
}

/// Why a request that was allowed got no usable answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Shown to the plugin as `http-error.failed`.
    Failed(String),
    /// Shown as `http-error.timeout`.
    Timeout,
}

/// A boxed future, so the seam is object-safe.
pub type Sending<'a> = Pin<Box<dyn Future<Output = Result<Answer, Failure>> + Send + 'a>>;

/// What sends a plugin's allowed request. Production uses [`Reqwest`]; tests use [`Recorded`].
pub trait PluginHttp: Send + Sync + Debug {
    fn send(&self, request: Outbound) -> Sending<'_>;
}

/// Why the rules refused a request; shown to the plugin as `http-error.refused`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

/// The address's lowercase host, checked against the rules and the plugin's grants.
pub fn allow(
    plugin: &str,
    granted: impl IntoIterator<Item = impl AsRef<str>>,
    method: Method,
    url: &str,
    headers: Vec<(String, String)>,
    body: Option<(String, String)>,
    loopback_http: bool,
) -> Result<Outbound, Refused> {
    let refused = |reason: &str| Refused(reason.to_owned());
    let parsed = reqwest::Url::parse(url).map_err(|_| refused("The address is not a valid URL."))?;
    let host = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| refused("The address has no host."))?;
    let loopback = loopback_http && parsed.scheme() == "http" && ["127.0.0.1", "localhost"].contains(&host.as_str());
    if parsed.scheme() != "https" && !loopback {
        return Err(refused("Plugins may only use https."));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(refused("Addresses may not carry credentials."));
    }
    let allowed = granted.into_iter().any(|permission| {
        permission
            .as_ref()
            .strip_prefix(NETWORK_PREFIX)
            .is_some_and(|pattern| match pattern.strip_prefix('*') {
                Some(suffix) => host.ends_with(suffix),
                None => host == pattern,
            })
    });
    if !allowed {
        return Err(Refused(format!("The owner has not granted '{NETWORK_PREFIX}{host}'.")));
    }
    if let Some((name, _)) = headers
        .iter()
        .find(|(name, _)| RESERVED.contains(&name.to_ascii_lowercase().as_str()))
    {
        return Err(Refused(format!("The server sets {name} itself.")));
    }
    let mut headers = headers;
    let body = match body {
        Some((text, content_type)) => {
            if length(&text) > MAX_SENT {
                return Err(refused("Requests are limited to 1 MiB."));
            }
            headers.push(("Content-Type".into(), content_type));
            Some(text)
        }
        None => None,
    };
    headers.push(("User-Agent".into(), format!("WordPerch-plugin/{plugin}")));
    Ok(Outbound {
        method,
        url: url.to_owned(),
        headers,
        body,
    })
}

/// Sends with reqwest and rustls: Mozilla's roots, no redirects, no proxy, Kotlin's time limits.
#[derive(Debug, Clone)]
pub struct Reqwest {
    client: reqwest::Client,
}

fn tls() -> rustls::ClientConfig {
    static TLS: OnceLock<rustls::ClientConfig> = OnceLock::new();
    TLS.get_or_init(|| {
        #[expect(
            deprecated,
            reason = "aws-lc-rs's OpenSSL licence isn't allowed, so ring, without post-quantum exchange"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap_or_else(|_| unreachable!("ring supports the default protocol versions"))
            .with_root_certificates(roots)
            .with_no_client_auth()
    })
    .clone()
}

impl Reqwest {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls())
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self { client })
    }

    async fn exchange(&self, request: Outbound) -> Result<Answer, Failure> {
        let mut builder = match request.method {
            Method::Get => self.client.get(&request.url),
            Method::Post => self.client.post(&request.url),
        };
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        if let Some(body) = request.body {
            builder = builder.body(body);
        }
        let failed = |error: reqwest::Error| {
            if error.is_timeout() {
                Failure::Timeout
            } else {
                Failure::Failed("The host could not be reached.".into())
            }
        };
        let mut response = builder.send().await.map_err(failed)?;
        let status = response.status().as_u16();
        let mut headers: Vec<(String, Vec<String>)> = Vec::new();
        for (name, value) in response.headers() {
            let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
            match headers.iter_mut().find(|(known, _)| known == name.as_str()) {
                Some((_, values)) => values.push(value),
                None => headers.push((name.as_str().to_owned(), vec![value])),
            }
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(failed)? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_BODY {
                return Err(Failure::Failed("The response is larger than 4 MiB.".into()));
            }
        }
        Ok(Answer { status, body, headers })
    }
}

impl PluginHttp for Reqwest {
    fn send(&self, request: Outbound) -> Sending<'_> {
        Box::pin(self.exchange(request))
    }
}

/// Recorded answers for tests: each `(method, url)` answers as recorded, and any other request fails and is kept in
/// [`Recorded::unrecorded`], which a test asserts is empty. Nothing reaches the network.
#[derive(Debug, Default)]
pub struct Recorded {
    answers: Mutex<HashMap<(Method, String), Result<Answer, Failure>>>,
    sent: Mutex<Vec<Outbound>>,
    unrecorded: Mutex<Vec<String>>,
}

impl Recorded {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Answers `method url` with `status` and `body`.
    pub fn answer(&self, method: Method, url: &str, status: u16, body: &str, headers: &[(&str, &str)]) {
        let headers = headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), vec![(*value).to_owned()]))
            .collect();
        let answer = Answer {
            status,
            body: body.as_bytes().to_vec(),
            headers,
        };
        self.record(method, url, Ok(answer));
    }

    /// Answers `method url` with `outcome`, such as a failure or raw bytes.
    pub fn record(&self, method: Method, url: &str, outcome: Result<Answer, Failure>) {
        lock(&self.answers).insert((method, url.to_owned()), outcome);
    }

    /// Every request sent, in order.
    pub fn sent(&self) -> Vec<Outbound> {
        lock(&self.sent).clone()
    }

    /// The requests no answer was recorded for.
    pub fn unrecorded(&self) -> Vec<String> {
        lock(&self.unrecorded).clone()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PluginHttp for Recorded {
    fn send(&self, request: Outbound) -> Sending<'_> {
        let key = (request.method, request.url.clone());
        lock(&self.sent).push(request);
        let outcome = lock(&self.answers).get(&key).cloned().unwrap_or_else(|| {
            lock(&self.unrecorded).push(format!("{:?} {}", key.0, key.1));
            Err(Failure::Failed("No answer was recorded for this request.".into()))
        });
        Box::pin(std::future::ready(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(url: &str, granted: &[&str], loopback: bool) -> Result<Outbound, Refused> {
        allow("fixture.lab", granted, Method::Get, url, Vec::new(), None, loopback)
    }

    #[test]
    fn the_rules_are_kotlins() {
        let network = ["network:upstream.example", "network:*.example.org"];
        assert!(check("https://upstream.example/a?b=c", &network, false).is_ok());
        assert!(check("https://api.example.org/", &network, false).is_ok());
        assert!(check("https://UPSTREAM.example/", &network, false).is_ok());
        let refusal = |url: &str, loopback: bool| check(url, &network, loopback).unwrap_err().0;
        assert_eq!(
            refusal("http://upstream.example/", false),
            "Plugins may only use https."
        );
        assert_eq!(
            refusal("https://user:pw@upstream.example/", false),
            "Addresses may not carry credentials."
        );
        assert_eq!(
            refusal("https://other.example/", false),
            "The owner has not granted 'network:other.example'."
        );
        assert_eq!(
            refusal("https://example.org/", false),
            "The owner has not granted 'network:example.org'."
        );
        assert_eq!(refusal("http://127.0.0.1:9/", false), "Plugins may only use https.");
        assert_eq!(
            refusal("http://127.0.0.1:9/", true),
            "The owner has not granted 'network:127.0.0.1'."
        );
        assert!(check("http://127.0.0.1:9/", &["network:127.0.0.1"], true).is_ok());
        assert_eq!(refusal("not a url", false), "The address is not a valid URL.");
    }

    #[test]
    fn the_server_sets_the_agent_and_content_type() {
        let sent = allow(
            "fixture.lab",
            ["network:upstream.example"],
            Method::Post,
            "https://upstream.example/",
            vec![("Accept".into(), "application/json".into())],
            Some(("{}".into(), "application/json".into())),
            false,
        )
        .unwrap_or_else(|refused| panic!("{refused:?}"));
        assert_eq!(
            sent.headers,
            [
                ("Accept".to_owned(), "application/json".to_owned()),
                ("Content-Type".to_owned(), "application/json".to_owned()),
                ("User-Agent".to_owned(), "WordPerch-plugin/fixture.lab".to_owned()),
            ]
        );
        let big = allow(
            "p",
            ["network:upstream.example"],
            Method::Post,
            "https://upstream.example/",
            Vec::new(),
            Some(("x".repeat(MAX_SENT + 1), "text/plain".into())),
            false,
        );
        assert_eq!(big, Err(Refused("Requests are limited to 1 MiB.".into())));
        let agent = allow(
            "p",
            ["network:upstream.example"],
            Method::Get,
            "https://upstream.example/",
            vec![("user-agent".into(), "me".into())],
            None,
            false,
        );
        assert_eq!(agent, Err(Refused("The server sets user-agent itself.".into())));
    }
}
