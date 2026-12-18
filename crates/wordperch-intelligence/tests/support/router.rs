//! A stand-in for OpenRouter's JSON API on this machine's loopback, in the shapes `tests/integration/router.py`
//! serves (ported from Kotlin's `StandInRouter`), with the fields the checks before sending read. Every key is
//! synthetic and built from pieces; nothing reaches the network.

#![allow(dead_code, reason = "each test file uses part of it")]

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};

pub(crate) const MODEL: &str = "synthetic/lantern-small:free";
pub(crate) const PAID: &str = "synthetic/lantern-small";

/// A key OpenRouter accepts, in its shape but synthetic.
pub(crate) fn good() -> String {
    format!("sk-or-v1-{}", "5e".repeat(32))
}

pub(crate) fn other() -> String {
    format!("sk-or-v1-{}", "a7".repeat(32))
}

/// A well-shaped key the stand-in refuses.
pub(crate) fn refused() -> String {
    format!("sk-or-v1-{}", "0d".repeat(32))
}

/// One request the stand-in saw: its method, its path with the query, and its bearer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) method: String,
    pub(crate) target: String,
    pub(crate) bearer: String,
}

#[derive(Default)]
struct State {
    seen: Vec<Seen>,
    /// Answers queued for a path (without the API prefix), used once each before the defaults.
    queued: BTreeMap<String, VecDeque<(u16, String)>>,
    /// Answers that replace a path's default.
    fixed: BTreeMap<String, (u16, String)>,
}

pub(crate) struct Router {
    pub(crate) base: String,
    state: Arc<Mutex<State>>,
}

pub(crate) fn key_limits(remaining: &Value) -> Value {
    json!({"data": {"label": "synthetic", "limit": 1, "usage": 0.5, "limit_remaining": remaining, "limit_reset": null,
        "is_free_tier": false, "is_management_key": false, "is_provisioning_key": false, "organization_id": null,
        "rate_limit": {"requests": 10, "interval": "10s"}}})
}

pub(crate) fn endpoints(model: &str) -> Value {
    let price = if model.ends_with(":free") { "0" } else { "0.000001" };
    json!({"data": {"id": model, "name": model,
        "architecture": {"input_modalities": ["text"], "output_modalities": ["text"]},
        "endpoints": [{"name": format!("Synthetic | {model}"), "provider_name": "Synthetic", "tag": "synthetic",
            "context_length": 32768, "pricing": {"prompt": price, "completion": price, "request": "0", "image": "0"},
            "status": 0, "supported_parameters": ["max_tokens", "temperature", "structured_outputs"]}]}})
}

/// OpenRouter's record of a generation, as a reply reported it.
pub(crate) fn record(id: &str, model: &str, input: i64, output: i64, cost: &str) -> Value {
    json!({"data": {"id": id, "model": model, "provider_name": "Synthetic", "native_tokens_prompt": input,
        "native_tokens_completion": output, "total_cost": cost.parse::<f64>().unwrap_or(0.0), "cancelled": false,
        "is_byok": false, "finish_reason": "stop", "streamed": true}})
}

fn default(path: &str, bearer: &str) -> (u16, String) {
    if ![good(), other()].contains(&bearer.to_owned()) {
        return (
            401,
            json!({"error": {"code": 401, "message": "User not found."}}).to_string(),
        );
    }
    let route = path.split('?').next().unwrap_or(path);
    match route {
        "/key" => (200, key_limits(&json!(0.5)).to_string()),
        "/models/user" => (
            200,
            json!({"data": [{"id": MODEL}, {"id": PAID}, {"id": "synthetic/other"}]}).to_string(),
        ),
        _ if route.starts_with("/models/") && route.ends_with("/endpoints") => {
            let model = &route["/models/".len()..route.len() - "/endpoints".len()];
            (200, endpoints(model).to_string())
        }
        _ => (404, json!({"error": {"code": 404}}).to_string()),
    }
}

impl Router {
    pub(crate) async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}/api/v1", listener.local_addr().unwrap().port());
        let state: Arc<Mutex<State>> = Arc::default();
        let shared = Arc::clone(&state);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let state = Arc::clone(&shared);
                tokio::spawn(async move { serve(stream, &state).await });
            }
        });
        Self { base, state }
    }

    /// The next request to `path` (such as `/key`) answers this, once.
    pub(crate) fn queue(&self, path: &str, status: u16, body: &Value) {
        let mut state = self.state.lock().unwrap();
        state
            .queued
            .entry(path.to_owned())
            .or_default()
            .push_back((status, body.to_string()));
    }

    /// Every request to `path` answers this.
    pub(crate) fn fix(&self, path: &str, status: u16, body: &Value) {
        self.state
            .lock()
            .unwrap()
            .fixed
            .insert(path.to_owned(), (status, body.to_string()));
    }

    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.state.lock().unwrap().seen.clone()
    }
}

async fn serve(stream: tokio::net::TcpStream, state: &Mutex<State>) {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut head = String::new();
    if reader.read_line(&mut head).await.unwrap_or(0) == 0 {
        return;
    }
    let mut bearer = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await.unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("authorization")
        {
            bearer = value.trim().trim_start_matches("Bearer ").to_owned();
        }
    }
    let mut parts = head.split_whitespace();
    let (method, target) = (
        parts.next().unwrap_or("").to_owned(),
        parts.next().unwrap_or("").to_owned(),
    );
    let path = target.strip_prefix("/api/v1").unwrap_or(&target).to_owned();
    let (status, body) = {
        let mut state = state.lock().unwrap();
        state.seen.push(Seen {
            method,
            target: path.clone(),
            bearer: bearer.clone(),
        });
        let route = path.split('?').next().unwrap_or(&path).to_owned();
        let queued = state.queued.get_mut(&path).and_then(VecDeque::pop_front);
        let queued = queued.or_else(|| state.queued.get_mut(&route).and_then(VecDeque::pop_front));
        queued
            .or_else(|| state.fixed.get(&path).cloned())
            .or_else(|| state.fixed.get(&route).cloned())
            .unwrap_or_else(|| default(&path, &bearer))
    };
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = write.write_all(reply.as_bytes()).await;
    let _ = write.shutdown().await;
}
