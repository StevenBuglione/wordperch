//! A WordPerch client that records every exchange and judges each reply against the contract.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Method;
use reqwest::blocking::Client as Http;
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
    pub body: Option<Value>,
    pub problems: Vec<String>,
}

/// A reply: its status and, when it is JSON, its body.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Option<Value>,
    pub headers: reqwest::header::HeaderMap,
}

impl Reply {
    /// The JSON body, or an error naming what was expected.
    pub fn json(&self) -> anyhow::Result<&Value> {
        self.body.as_ref().context("expected a JSON reply")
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

/// Who is asking: a cookie (`name=value`), or nobody.
#[derive(Debug, Clone, Copy)]
pub enum As<'a> {
    Nobody,
    Cookie(&'a str),
}

/// A client bound to one server.
#[derive(Debug)]
pub struct Client {
    pub origin: String,
    http: Http,
    contract: Arc<Contract>,
    log: Mutex<Vec<Exchange>>,
    scenario: Mutex<String>,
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

    /// Any request. The browser-like `Origin` header goes on every request, as the reader's does. A string body
    /// sent with its own `Content-Type` header goes as it is (a form, say); any other body is sent as JSON.
    pub fn send(
        &self,
        method: Method,
        who: As<'_>,
        target: &str,
        body: Option<&Value>,
        headers: &[(&str, &str)],
    ) -> anyhow::Result<Reply> {
        let name = method.as_str().to_owned();
        let mut request = self.http.request(method, format!("{}{target}", self.origin));
        if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("origin")) {
            request = request.header("Origin", &self.origin);
        }
        if let As::Cookie(cookie) = who {
            request = request.header("Cookie", cookie);
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if let Some(body) = body {
            request = match body {
                Value::String(raw)
                    if headers
                        .iter()
                        .any(|(name, _)| name.eq_ignore_ascii_case("content-type")) =>
                {
                    request.body(raw.clone())
                }
                _ => request.json(body),
            };
        }
        let response = request.send().with_context(|| format!("{name} {target}"))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let json = headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("application/json"));
        let bytes = response.bytes()?;
        if !self.record {
            return Ok(Reply {
                status,
                body: None,
                headers,
            });
        }
        let body = if json && !bytes.is_empty() {
            serde_json::from_slice(&bytes).ok()
        } else {
            None
        };
        let path = target.split('?').next().unwrap_or(target);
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
                body: body.as_ref().map(|b| self.origin_neutral(b)),
                problems,
            });
        Ok(Reply { status, body, headers })
    }

    /// A reply with the server's own origin in it (the OIDC callback address) is recorded with `<origin>` instead,
    /// so two servers on different ports compare alike.
    fn origin_neutral(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(text.replace(&self.origin, "<origin>")),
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
