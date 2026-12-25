mod body;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Method;
use reqwest::blocking::{Client as Http, RequestBuilder};
use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::contract::Contract;
use body::{decoded, masked_xml, typed};
pub use body::{fnv, mask_times, unzipped, xml_lines};

mod live;
pub use live::{Frame, PING, Talk};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Exchange {
    pub scenario: String,
    pub method: String,
    pub target: String,
    pub operation: Option<String>,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Option<Value>,
    pub raw: Option<(usize, u64)>,
    pub problems: Vec<String>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub limit: u32,
    pub remaining: u32,
    pub reset: u64,
}

pub fn bucket(method: &str, path: &str) -> Option<&'static str> {
    match (method, path) {
        (
            "POST",
            "/api/v2/auth/wordperch"
            | "/api/v2/auth/enroll"
            | "/api/v2/auth/recover"
            | "/api/v2/me/account"
            | "/api/v2/auth/passkeys/register"
            | "/api/v2/auth/passkeys/save"
            | "/api/v2/auth/passkeys/challenge"
            | "/api/v2/auth/passkeys/authenticate"
            | "/api/v2/auth/passkeys/clear",
        ) => Some("reader-sign-in"),
        ("POST", p)
            if p == "/api/v2/pairings"
                || p.starts_with("/api/v2/pairings/")
                || p.starts_with("/api/v2/agent-requests")
                || p.starts_with("/api/v2/admin/agent-requests/") =>
        {
            Some("display-pairing")
        }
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

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Option<Value>,
    pub headers: HeaderMap,
    pub raw: Option<(usize, u64)>,
}

impl Reply {
    pub fn json(&self) -> anyhow::Result<&Value> {
        self.body.as_ref().context("expected a JSON reply")
    }

    pub fn header_values(&self, name: &str) -> Vec<&str> {
        self.headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect()
    }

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

#[derive(Debug, Clone, Copy)]
pub enum As<'a> {
    Nobody,
    Cookie(&'a str),
    Bearer(&'a str),
}

#[derive(Debug, Clone, Copy)]
pub enum Payload<'a> {
    None,
    Json(&'a Value),
    Raw(&'a str, &'a [u8]),
}

#[derive(Debug, Clone, Copy)]
struct Call<'a> {
    who: As<'a>,
    target: &'a str,
    payload: Payload<'a>,
    headers: &'a [(&'a str, &'a str)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Judge {
    Whole,
    Status,
    Nothing,
}

pub const NO_ORIGIN: (&str, &str) = ("Origin", "");

#[derive(Debug)]
pub struct Client {
    pub origin: String,
    http: Http,
    contract: Arc<Contract>,
    log: Mutex<Vec<Exchange>>,
    scenario: Mutex<String>,
    windows: Mutex<std::collections::HashMap<&'static str, Window>>,
    exchanged: Mutex<Option<std::time::Instant>>,
    record: bool,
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

    pub fn lean(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        Ok(Self {
            record: false,
            decode: false,
            ..Self::new(origin, contract)?
        })
    }

    pub fn lean_json(origin: &str, contract: Arc<Contract>) -> anyhow::Result<Self> {
        Ok(Self {
            record: false,
            ..Self::new(origin, contract)?
        })
    }

    pub fn unrecorded(&self) -> anyhow::Result<Self> {
        Self::new(&self.origin, Arc::clone(&self.contract))
    }

    pub fn window(&self, bucket: &str) -> Option<Window> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(bucket)
            .copied()
    }

    pub fn since_exchange(&self) -> Option<Duration> {
        self.exchanged
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|at| at.elapsed())
    }

    pub fn forget_window(&self, bucket: &str) {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(bucket);
    }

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
            _ if status == 429 => {
                if let Some(window) = windows.get_mut(bucket) {
                    window.remaining = 0;
                }
            }
            _ => {}
        }
    }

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

    pub fn post_raw(&self, who: As<'_>, target: &str, content_type: &str, body: &[u8]) -> anyhow::Result<Reply> {
        self.send_payload(Method::POST, who, target, Payload::Raw(content_type, body), &[])
    }

    pub fn unlisted(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        self.unlisted_payload(method, who, target, Payload::None, headers)
    }

    pub fn unlisted_payload(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        payload: Payload<'_>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let call = Call {
            who,
            target,
            payload,
            headers,
        };
        let reply = self.exchange(method, call, false)?;
        if self.record {
            self.record(&name, target, &reply, Judge::Nothing);
        }
        Ok(reply)
    }

    pub fn thrown(&self, method: Method, who: As<'_>, target: &str, payload: Payload<'_>) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let call = Call {
            who,
            target,
            payload,
            headers: &[],
        };
        let reply = self.exchange(method, call, false)?;
        if self.record {
            self.record(&name, target, &reply, Judge::Nothing);
        }
        Ok(reply)
    }

    pub fn send_payload(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        payload: Payload<'_>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        let call = Call {
            who,
            target,
            payload,
            headers,
        };
        self.exchange(method, call, self.record)
    }

    pub fn wait_for(
        &self,
        who: As<'_>,
        target: &str,
        seconds: u64,
        done: impl Fn(&Reply) -> bool,
    ) -> anyhow::Result<()> {
        let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
        loop {
            let call = Call {
                who,
                target,
                payload: Payload::None,
                headers: &[],
            };
            let reply = self.exchange(Method::GET, call, false)?;
            if done(&reply) {
                return Ok(());
            }
            if std::time::Instant::now() > deadline {
                bail!("GET {target} didn't settle in {seconds} s");
            }
            crate::clock::pause(Duration::from_millis(50));
        }
    }

    fn exchange(&self, method: Method, call: Call<'_>, record: bool) -> anyhow::Result<Reply> {
        let Call {
            who,
            target,
            payload,
            headers,
        } = call;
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
            if name.eq_ignore_ascii_case("origin") && value.is_empty() {
                continue;
            }
            request = request.header(*name, value.as_bytes());
        }
        request
    }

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
            other @ (Value::Null | Value::Bool(_) | Value::Number(_)) => other.clone(),
        }
    }
}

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
