//! A WordPerch client that records every exchange and judges each reply against the contract.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Method;
use reqwest::blocking::Client as Http;
use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::contract::Contract;

/// One request and its reply, as both servers in a comparison saw it.
#[derive(Debug, Clone)]
pub struct Exchange {
    pub scenario: String,
    pub method: String,
    /// The request path and query, without the origin.
    pub target: String,
    pub operation: Option<String>,
    pub status: u16,
    /// The headers the comparison looks at ([`COMPARED`]), lower-cased, in the order they came, duplicates kept.
    pub headers: Vec<(String, String)>,
    pub body: Option<Value>,
    /// A body that isn't JSON: its length and a hash, compared in place of `Content-Length`.
    pub raw: Option<(usize, u64)>,
    pub problems: Vec<String>,
}

/// The reply headers a comparison checks. `Date`, `Content-Length` (the body is compared instead), `Connection`
/// and `Transfer-Encoding` legitimately differ and are left out.
pub const COMPARED: &[&str] = &[
    "set-cookie",
    "cache-control",
    "x-content-type-options",
    "content-type",
    "etag",
    "content-security-policy",
    "location",
    "retry-after",
    "x-ratelimit-limit",
    "x-ratelimit-remaining",
    "x-ratelimit-reset",
    "vary",
];

/// A rate-limit window as the server last described it: requests left, and when it ends (Unix seconds, rounded
/// up, as `X-RateLimit-Reset` gives it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub limit: u32,
    pub remaining: u32,
    pub reset: u64,
}

/// The rate-limit bucket a request counts against, if any. Buckets are installation-wide: every request to the
/// route counts, refused or not.
pub fn bucket(method: &str, path: &str) -> Option<&'static str> {
    match (method, path) {
        ("POST", "/api/v2/auth/kavita") => Some("reader-sign-in"),
        ("POST", p) if p == "/api/v2/pairings" || p.starts_with("/api/v2/pairings/") => Some("display-pairing"),
        ("GET", "/api/v2/auth/oidc/start" | "/api/v2/auth/oidc/callback")
        | ("POST", "/api/v2/auth/oidc/backchannel-logout") => Some("oidc-sign-in"),
        _ => None,
    }
}

/// A reply: its status and, when it is JSON, its body.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Option<Value>,
    pub headers: HeaderMap,
}

impl Reply {
    /// The JSON body, or an error naming what was expected.
    pub fn json(&self) -> anyhow::Result<&Value> {
        self.body.as_ref().context("expected a JSON reply")
    }

    /// Every value of a header, in order.
    pub fn header_values(&self, name: &str) -> Vec<&str> {
        self.headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect()
    }

    /// The `name=value` pair of a cookie this reply sets.
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.header_values("set-cookie")
            .into_iter()
            .filter_map(|v| v.split(';').next())
            .find(|pair| pair.split_once('=').is_some_and(|(n, _)| n.trim() == name))
            .map(|pair| pair.trim().to_owned())
    }

    pub fn expect(self, status: u16) -> anyhow::Result<Self> {
        if self.status != status {
            bail!(
                "expected HTTP {status}, got {} ({})",
                self.status,
                self.body.as_ref().map_or_else(String::new, Value::to_string)
            );
        }
        Ok(self)
    }
}

/// Who is asking: cookies (`name=value`, several joined with `; `), a script's API key, or nobody.
#[derive(Debug, Clone, Copy)]
pub enum As<'a> {
    Nobody,
    Cookie(&'a str),
    Bearer(&'a str),
}

/// What a request carries.
#[derive(Debug, Clone, Copy)]
pub enum Payload<'a> {
    None,
    Json(&'a Value),
    /// Bytes with their content type.
    Raw(&'a str, &'a [u8]),
}

/// Pass as a header to send no `Origin` at all.
pub const NO_ORIGIN: (&str, &str) = ("Origin", "");

/// A client bound to one server.
#[derive(Debug)]
pub struct Client {
    pub origin: String,
    http: Http,
    contract: Arc<Contract>,
    log: Mutex<Vec<Exchange>>,
    scenario: Mutex<String>,
    windows: Mutex<std::collections::HashMap<&'static str, Window>>,
    /// Off for load: no recording and no judging, so the client costs as little as possible.
    record: bool,
}

impl Client {
    pub fn new(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        let http = Http::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            origin: origin.trim_end_matches('/').to_owned(),
            http,
            contract,
            log: Mutex::default(),
            scenario: Mutex::default(),
            windows: Mutex::default(),
            record: true,
        })
    }

    /// A client for load: it neither records nor judges.
    pub fn lean(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        Ok(Self {
            record: false,
            ..Self::new(origin, contract)?
        })
    }

    /// The last rate-limit window this server described for a bucket.
    pub fn window(&self, bucket: &str) -> Option<Window> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(bucket)
            .copied()
    }

    /// Forgets a bucket's window, once it is known to have ended.
    pub fn forget_window(&self, bucket: &str) {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(bucket);
    }

    fn track_window(&self, bucket: &'static str, status: u16, headers: &HeaderMap) {
        let number = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok())
        };
        let mut windows = self.windows.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match (
            number("x-ratelimit-limit"),
            number("x-ratelimit-remaining"),
            number("x-ratelimit-reset"),
        ) {
            (Some(limit), Some(remaining), Some(reset)) => {
                windows.insert(
                    bucket,
                    Window {
                        limit: u32::try_from(limit).unwrap_or(u32::MAX),
                        remaining: u32::try_from(remaining).unwrap_or(u32::MAX),
                        reset,
                    },
                );
            }
            // A refusal for the rate carries no window headers, only `Retry-After`.
            _ if status == 429 => {
                if let Some(window) = windows.get_mut(bucket) {
                    window.remaining = 0;
                }
            }
            _ => {}
        }
    }

    pub fn begin(&self, scenario: &str) {
        scenario.clone_into(&mut self.scenario.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    }

    /// Everything sent so far, in order.
    pub fn exchanges(&self) -> Vec<Exchange> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn get(&self, who: As<'_>, target: &str) -> anyhow::Result<Reply> {
        self.send(Method::GET, who, target, None, &[])
    }

    pub fn post(&self, who: As<'_>, target: &str, body: &Value) -> anyhow::Result<Reply> {
        self.send(Method::POST, who, target, Some(body), &[])
    }

    pub fn put(&self, who: As<'_>, target: &str, body: &Value) -> anyhow::Result<Reply> {
        self.send(Method::PUT, who, target, Some(body), &[])
    }

    pub fn delete(&self, who: As<'_>, target: &str) -> anyhow::Result<Reply> {
        self.send(Method::DELETE, who, target, None, &[])
    }

    /// Any request with a body or none. The browser-like `Origin` header goes on every request, as the reader's does;
    /// pass [`NO_ORIGIN`] to leave it out, or another `Origin` to replace it. A string body sent with its own
    /// `Content-Type` header goes as it is (a form, say); any other body is sent as JSON.
    pub fn send(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        body: Option<&Value>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        self.send_payload(method, who, target, body.map_or(Payload::None, Payload::Json), headers)
    }

    /// A POST with a body that may not be JSON at all, to check how a route refuses it.
    pub fn post_raw(&self, who: As<'_>, target: &str, content_type: &str, body: &[u8]) -> anyhow::Result<Reply> {
        self.send_payload(Method::POST, who, target, Payload::Raw(content_type, body), &[])
    }

    /// Any request, with any body.
    pub fn send_payload(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        payload: Payload<'_>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        self.exchange(method, who, target, payload, headers, self.record)
    }

    /// GETs `target` without recording, until `done` accepts the reply or `seconds` pass: for work a server
    /// finishes after it answered, such as logging a key's use. The number of polls may differ between servers,
    /// so none of them is compared.
    pub fn wait_for(
        &self,
        who: As<'_>,
        target: &str,
        seconds: u64,
        done: impl Fn(&Reply) -> bool,
    ) -> anyhow::Result<()> {
        let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
        loop {
            let reply = self.exchange(Method::GET, who, target, Payload::None, &[], false)?;
            if done(&reply) {
                return Ok(());
            }
            if std::time::Instant::now() > deadline {
                bail!("GET {target} didn't settle in {seconds} s");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn exchange(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        payload: Payload<'_>,
        headers: &[(&str, &str)],
        record: bool,
    ) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let mut request = self.http.request(method, format!("{}{target}", self.origin));
        if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("origin")) {
            request = request.header("Origin", &self.origin);
        }
        match who {
            As::Nobody => {}
            As::Cookie(cookie) => request = request.header("Cookie", cookie),
            As::Bearer(key) => request = request.header("Authorization", format!("Bearer {key}")),
        }
        for (name, value) in headers {
            // An empty Origin means none at all, as a non-browser client sends.
            if name.eq_ignore_ascii_case("origin") && value.is_empty() {
                continue;
            }
            request = request.header(*name, *value);
        }
        match payload {
            Payload::None => {}
            Payload::Json(Value::String(raw))
                if headers
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case("content-type")) =>
            {
                request = request.body(raw.clone());
            }
            Payload::Json(body) => request = request.json(body),
            Payload::Raw(content_type, body) => {
                request = request.header("Content-Type", content_type).body(body.to_vec());
            }
        }
        let response = request.send().with_context(|| format!("{name} {target}"))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let json = headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("application/json"));
        let bytes = response.bytes()?;
        let path = target.split('?').next().unwrap_or(target);
        if let Some(bucket) = bucket(&name, path) {
            self.track_window(bucket, status, &headers);
        }
        let body: Option<Value> = if json && !bytes.is_empty() && (record || self.record) {
            serde_json::from_slice(&bytes).ok()
        } else {
            None
        };
        if !record {
            return Ok(Reply { status, body, headers });
        }
        let raw = (body.is_none() && !bytes.is_empty()).then(|| (bytes.len(), fnv(&bytes)));
        let recorded = headers
            .iter()
            .filter(|(name, _)| COMPARED.contains(&name.as_str()))
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    self.origin_neutral_text(&String::from_utf8_lossy(value.as_bytes())),
                )
            })
            .collect();
        let operation = self.contract.operation(&name, path);
        let problems = match operation {
            Some(op) => self.contract.judge(op, status, body.as_ref()),
            None if path.starts_with("/api/") => vec![format!("{name} {path} is not in the contract")],
            None => Vec::new(),
        };
        let scenario = self
            .scenario
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Exchange {
                scenario,
                method: name,
                target: recorded_target(target),
                operation: operation.map(|o| o.id.clone()),
                status,
                headers: recorded,
                body: body.as_ref().map(|b| self.origin_neutral(b)),
                raw,
                problems,
            });
        Ok(Reply { status, body, headers })
    }

    /// A reply with the server's own origin in it (the OIDC callback address) is recorded with `<origin>` instead,
    /// so two servers on different ports compare alike.
    /// Text with this server's origin, plain or form-encoded (as in an OIDC `redirect_uri`), as `<origin>`.
    fn origin_neutral_text(&self, text: &str) -> String {
        let encoded = self.origin.replace(':', "%3A").replace('/', "%2F");
        text.replace(&self.origin, "<origin>").replace(&encoded, "<origin>")
    }

    fn origin_neutral(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.origin_neutral_text(text)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.origin_neutral(v)).collect()),
            Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), self.origin_neutral(v))).collect()),
            other => other.clone(),
        }
    }
}

/// The OIDC callback's `state` and `code` are new on every sign-in; the record keeps only their names.
fn recorded_target(target: &str) -> String {
    let Some((path, query)) = target.split_once('?') else {
        return target.to_owned();
    };
    let query: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name @ ("state" | "code"), _)) => format!("{name}=<random>"),
            _ => pair.to_owned(),
        })
        .collect();
    format!("{path}?{}", query.join("&"))
}

/// FNV-1a, for comparing bodies that aren't JSON.
pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}
