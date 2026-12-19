//! A WordPerch client that records every exchange and judges each reply against the contract.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Method;
use reqwest::blocking::{Client as Http, RequestBuilder};
use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::contract::Contract;

mod live;
pub use live::{Frame, PING};

/// One request and its reply, as both servers in a comparison saw it. It serialises as a recording keeps it
/// ([`crate::golden`]).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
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
    "content-disposition",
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
        // A study ticket's state and cancel share the pairing bucket, the TV's included.
        ("GET" | "POST", p)
            if [
                "/api/v2/intelligence/operations/",
                "/api/v2/display/intelligence/operations/",
            ]
            .iter()
            .any(|base| p.starts_with(base))
                && (method == "GET") != p.ends_with("/cancel") =>
        {
            Some("display-pairing")
        }
        ("GET", "/api/v2/auth/oidc/start" | "/api/v2/auth/oidc/callback")
        | ("POST", "/api/v2/auth/oidc/backchannel-logout") => Some("oidc-sign-in"),
        ("GET", p) if p == "/opds" || p.starts_with("/opds/") => Some("reading-apps"),
        ("POST" | "GET" | "DELETE", "/mcp") => Some("agents"),
        _ => None,
    }
}

/// A reply: its status and, when it is JSON, its body.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Option<Value>,
    pub headers: HeaderMap,
    /// A body that isn't JSON: its length and FNV-1a hash, as the comparison records it.
    pub raw: Option<(usize, u64)>,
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

/// How an exchange is judged against the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Judge {
    /// Its status and body.
    Whole,
    /// Its status only: a stream's lines or a socket's frames aren't the declared body.
    Status,
    /// Not at all: a request the contract deliberately leaves out, which only the web framework answers
    /// ([`Client::unlisted`]).
    Nothing,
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
    /// When a TV last exchanged its pairing proof here: its pairing row stays for a replay window after.
    exchanged: Mutex<Option<std::time::Instant>>,
    /// Off for load: no recording and no judging, so the client costs as little as possible.
    record: bool,
    /// JSON bodies are decoded even when nothing is recorded: load needs the IDs that writes return.
    decode: bool,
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
            exchanged: Mutex::default(),
            record: true,
            decode: true,
        })
    }

    /// A client for load: it neither records nor judges.
    pub fn lean(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        Ok(Self {
            record: false,
            decode: false,
            ..Self::new(origin, contract)?
        })
    }

    /// A client for load that still decodes JSON replies, for the IDs that writes return.
    pub fn lean_json(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        Ok(Self {
            record: false,
            ..Self::new(origin, contract)?
        })
    }

    /// A client to the same server whose exchanges go to a log of its own that nothing compares or reports: for
    /// settling a server's state before the exchanges a scenario compares, where the number of tries may differ.
    pub fn unrecorded(&self) -> anyhow::Result<Self> {
        Self::new(&self.origin, Arc::clone(&self.contract))
    }

    /// The last rate-limit window this server described for a bucket.
    pub fn window(&self, bucket: &str) -> Option<Window> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(bucket)
            .copied()
    }

    /// How long ago a TV last exchanged its pairing proof on this server, if one has.
    pub fn since_exchange(&self) -> Option<Duration> {
        self.exchanged
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|at| at.elapsed())
    }

    /// Forgets a bucket's window, once it is known to have ended.
    pub fn forget_window(&self, bucket: &str) {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(bucket);
    }

    /// Notes the window a reply describes when `method` `target` counts against a bucket. Every way of sending
    /// calls this: a request the client doesn't see would start a server's window unnoticed.
    fn counted(&self, method: &str, target: &str, status: u16, headers: &HeaderMap) {
        let path = target.split('?').next().unwrap_or(target);
        if let Some(bucket) = bucket(method, path) {
            self.track_window(bucket, status, headers);
        }
        if method == "POST" && status == 200 && path.starts_with("/api/v2/pairings/") && path.ends_with("/exchange") {
            *self.exchanged.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
        }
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

    /// Records what a stand-in service received from the server (`suite::push`), as an exchange of its own: status
    /// 0, `target` naming the service and path, and `body` what the scenario read from the request, with only its
    /// random parts masked. Both servers of a comparison must send the same.
    pub fn observe(&self, target: &str, body: Value) {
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
                method: "RECEIVED".into(),
                target: target.to_owned(),
                operation: None,
                status: 0,
                headers: Vec::new(),
                body: Some(body),
                raw: None,
                problems: Vec::new(),
            });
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

    /// A request no operation of the contract describes, recorded and compared but not judged: an unknown path or
    /// method, `HEAD`, `OPTIONS`, a redirect or a reader file, which the web framework answers on its own, or a reply
    /// the contract doesn't declare because it is the framework's answer to an exception (#270).
    pub fn unlisted(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        self.unlisted_payload(method, who, target, Payload::None, headers)
    }

    /// [`Client::unlisted`] with a body.
    pub fn unlisted_payload(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        payload: Payload<'_>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let reply = self.exchange(method, who, target, payload, headers, false)?;
        if self.record {
            self.record(&name, target, &reply, Judge::Nothing);
        }
        Ok(reply)
    }

    /// [`Client::unlisted`] with a body, for an exception's reply the contract doesn't declare: the bare 500 with
    /// the exception's message, which the server answers for stored state that doesn't read (decision D5).
    pub fn thrown(&self, method: Method, who: As<'_>, target: &str, payload: Payload<'_>) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let reply = self.exchange(method, who, target, payload, &[], false)?;
        if self.record {
            self.record(&name, target, &reply, Judge::Nothing);
        }
        Ok(reply)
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
        let mut request = self.request(method, who, target, headers);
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
        let json = typed(&headers, "application/json");
        let bytes = response.bytes()?;
        self.counted(&name, target, status, &headers);
        let body = decoded(&headers, &bytes, json && (record || self.record || self.decode));
        let raw = (body.is_none() && !bytes.is_empty()).then(|| (bytes.len(), fnv(&bytes)));
        let reply = Reply {
            status,
            body,
            headers,
            raw,
        };
        if record {
            self.record(&name, target, &reply, Judge::Whole);
        }
        Ok(reply)
    }

    /// A request with the browser-like `Origin` (unless `headers` names one; an empty one sends none), the caller's
    /// credentials and `headers`.
    fn request(&self, method: Method, who: As<'_>, target: &str, headers: &[(&str, &str)]) -> RequestBuilder {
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
            // As bytes: a value outside ASCII goes as its UTF-8 bytes, which a server reads as ISO-8859-1.
            request = request.header(*name, value.as_bytes());
        }
        request
    }

    /// Logs one exchange, judged against the contract as `judge` says.
    fn record(&self, method: &str, target: &str, reply: &Reply, judge: Judge) {
        let path = target.split('?').next().unwrap_or(target);
        let operation = self
            .contract
            .operation(method, path)
            .filter(|_| judge != Judge::Nothing);
        let judged = if judge == Judge::Whole {
            reply.body.as_ref()
        } else {
            None
        };
        let problems = match operation {
            Some(op) => self.contract.judge(op, reply.status, judged),
            None if judge == Judge::Nothing => Vec::new(),
            // OpenAPI doesn't describe WebSockets; a socket's refusal is compared, not judged.
            None if method == "WEBSOCKET" => Vec::new(),
            None if path.starts_with("/api/") => vec![format!("{method} {path} is not in the contract")],
            None => Vec::new(),
        };
        let scenario = self
            .scenario
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let exchange = Exchange {
            scenario,
            method: method.to_owned(),
            target: recorded_target(target),
            operation: operation.map(|o| o.id.clone()),
            status: reply.status,
            headers: self.recorded_headers(&reply.headers),
            body: reply.body.as_ref().map(|b| self.origin_neutral(&masked_xml(b))),
            raw: reply.raw,
            problems,
        };
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(exchange);
    }

    /// A reply with the server's own origin in it (the OIDC callback address) is recorded with `<origin>` instead,
    /// so two servers on different ports compare alike.
    /// Text with this server's origin, plain or form-encoded (as in an OIDC `redirect_uri`), as `<origin>`.
    /// The headers an exchange records ([`COMPARED`]), with this server's origin taken out.
    fn recorded_headers(&self, headers: &HeaderMap) -> Vec<(String, String)> {
        headers
            .iter()
            .filter(|(name, _)| COMPARED.contains(&name.as_str()))
            .map(|(name, value)| {
                let value = String::from_utf8_lossy(value.as_bytes());
                (name.as_str().to_owned(), self.origin_neutral_text(&value))
            })
            .collect()
    }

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

/// A reply's body as it is compared: JSON when it is wanted, a ZIP's entries, an OPDS feed's lines ([`xml_lines`]),
/// otherwise nothing (its length and hash stand for it).
fn decoded(headers: &HeaderMap, bytes: &[u8], json: bool) -> Option<Value> {
    if json && !bytes.is_empty() {
        serde_json::from_slice(bytes).ok()
    } else if typed(headers, "application/zip") {
        unzipped(bytes)
    } else if typed(headers, "application/atom+xml") || typed(headers, "application/opensearchdescription+xml") {
        std::str::from_utf8(bytes).ok().map(xml_lines)
    } else {
        None
    }
}

/// An OPDS feed as `{"xml": [...]}`, one element per line, so a difference names its element. It is recorded
/// with [`masked_xml`] and otherwise compared exactly, its identifiers as everywhere else.
pub fn xml_lines(text: &str) -> Value {
    let lines: Vec<Value> = text
        .replace("><", ">\n<")
        .split('\n')
        .map(|line| Value::String(line.to_owned()))
        .collect();
    serde_json::json!({ "xml": lines })
}

/// A feed's lines ([`xml_lines`]) as they are recorded: times masked ([`mask_times`]) and a sealed cursor in a link
/// (fresh on every server) as `cursor=<cursor>`. Any other body as it is.
fn masked_xml(body: &Value) -> std::borrow::Cow<'_, Value> {
    let Some(lines) = body.get("xml").and_then(Value::as_array) else {
        return std::borrow::Cow::Borrowed(body);
    };
    let masked: Vec<Value> = lines
        .iter()
        .map(|line| Value::String(mask_link_cursors(&mask_times(line.as_str().unwrap_or_default()))))
        .collect();
    std::borrow::Cow::Owned(serde_json::json!({ "xml": masked }))
}

/// `cursor=` followed by a sealed cursor, as `cursor=<cursor>`.
fn mask_link_cursors(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("cursor=") {
        out.push_str(&rest[..at + 7]);
        rest = &rest[at + 7..];
        // A live cursor keeps its prefix in view.
        if let Some(sealed) = rest.strip_prefix("live.") {
            out.push_str("live.");
            rest = sealed;
        }
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        out.push_str(if end > 0 { "<cursor>" } else { "" });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A ZIP reply as its entries, in order: `{"zip": [{"name", "lines"}]}`, each file's text split into lines with its
/// times masked ([`mask_times`]). Two servers' archives differ in their bytes (compression, entry times) but must
/// hold the same files, in the same order, with the same text. `None` when it isn't a ZIP this reads.
pub fn unzipped(zip: &[u8]) -> Option<Value> {
    let le16 =
        |at: usize| -> Option<usize> { Some(usize::from(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?))) };
    let le32 = |at: usize| -> Option<usize> {
        usize::try_from(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?)).ok()
    };
    let end = (0..=zip.len().checked_sub(22)?)
        .rev()
        .find(|&at| zip[at..at + 4] == *b"PK\x05\x06")?;
    let (count, mut at) = (le16(end + 10)?, le32(end + 16)?);
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if zip.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (method, size) = (le16(at + 10)?, le32(at + 20)?);
        let (name_length, extra, comment) = (le16(at + 28)?, le16(at + 30)?, le16(at + 32)?);
        let local = le32(at + 42)?;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_length)?).into_owned();
        let data_at = local + 30 + le16(local + 26)? + le16(local + 28)?;
        let raw = zip.get(data_at..data_at + size)?;
        let data = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(raw).ok()?,
            _ => return None,
        };
        let lines: Vec<Value> = String::from_utf8_lossy(&data)
            .split('\n')
            .map(|line| Value::String(mask_times(line)))
            .collect();
        entries.push(serde_json::json!({"name": name, "lines": lines}));
        at += 46 + name_length + extra + comment;
    }
    Some(serde_json::json!({ "zip": entries }))
}

/// A line of an exported file with what depends on the moment masked: ISO instants (`<instant>`), dates written
/// `2026-03-04` or `2026/03/04` (`<date>`), and a JSON number under a key named like a time (`<time>`).
pub fn mask_times(line: &str) -> String {
    let b = line.as_bytes();
    let digits = |from: usize, n: usize| b.get(from..from + n).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let date = |at: usize| {
        digits(at, 4)
            && digits(at + 5, 2)
            && digits(at + 8, 2)
            && b[at + 4] == b[at + 7]
            && matches!(b[at + 4], b'-' | b'/')
    };
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < b.len() {
        if !line.is_char_boundary(i) || !date(i) {
            let c = line[i..].chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8().max(1);
            continue;
        }
        let mut end = i + 10;
        let clock = b.get(end) == Some(&b'T')
            && digits(end + 1, 2)
            && b.get(end + 3) == Some(&b':')
            && digits(end + 4, 2)
            && b.get(end + 6) == Some(&b':')
            && digits(end + 7, 2);
        if clock {
            end += 9;
            if b.get(end) == Some(&b'.') {
                end += 1;
                while b.get(end).is_some_and(u8::is_ascii_digit) {
                    end += 1;
                }
            }
            if b.get(end) == Some(&b'Z') {
                out.push_str("<instant>");
                i = end + 1;
                continue;
            }
        }
        out.push_str("<date>");
        i += 10;
    }
    timed_numbers(&out)
}

/// `"startedAt": 1772625600` or `"startedAt":1772625600` with the number as `<time>`, for keys named like a time.
fn timed_numbers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('"') {
        // The string's end, past any escaped quote.
        let bytes = rest.as_bytes();
        let mut close = open + 1;
        while close < bytes.len() && bytes[close] != b'"' {
            close += if bytes[close] == b'\\' { 2 } else { 1 };
        }
        if close >= bytes.len() {
            break;
        }
        let key = &rest[open + 1..close];
        let after = &rest[close + 1..];
        out.push_str(&rest[..=close]);
        rest = after;
        let Some(value) = after.strip_prefix(": ").or_else(|| after.strip_prefix(':')) else {
            continue;
        };
        let number = value.bytes().take_while(|c| c.is_ascii_digit() || *c == b'-').count();
        if number > 0 && crate::compare::is_time_name(key) {
            out.push_str(&after[..after.len() - value.len()]);
            out.push_str("<time>");
            rest = &value[number..];
        }
    }
    out.push_str(rest);
    out
}

/// Whether a reply's `Content-Type` starts with `kind`.
fn typed(headers: &HeaderMap, kind: &str) -> bool {
    headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with(kind))
}

/// FNV-1a, for comparing bodies that aren't JSON.
pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::bucket;

    #[test]
    fn a_tickets_state_counts_for_the_reader_and_the_tv() {
        for base in ["/api/v2", "/api/v2/display"] {
            let ticket = format!("{base}/intelligence/operations/t");
            assert_eq!(bucket("GET", &ticket), Some("display-pairing"));
            assert_eq!(bucket("POST", &format!("{ticket}/cancel")), Some("display-pairing"));
            assert_eq!(bucket("POST", &ticket), None);
        }
        assert_eq!(bucket("GET", "/api/v2/display/intelligence"), None);
    }
}
