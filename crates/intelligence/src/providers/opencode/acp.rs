use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;
use wordperch_agents::process::ContainerProcess;

use super::{OpenCodeFailure, OpenCodeProblem};
use crate::providers::lines::Lines;

pub(super) const MAX_OUTPUT: usize = 4 << 20;

#[derive(Default)]
pub(super) struct AcpState {
    replies: HashMap<i64, Map<String, Value>>,
    updates: Vec<Map<String, Value>>,
    next: i64,
    ended: bool,
    refused: Option<OpenCodeFailure>,
    pinned: Option<String>,
    session: Option<String>,
}

pub(super) struct Acp {
    process: Arc<ContainerProcess>,
    state: Arc<Mutex<AcpState>>,
    wake: Arc<Notify>,
}

fn text(o: &Map<String, Value>, name: &str) -> Option<String> {
    o.get(name).and_then(Value::as_str).map(str::to_owned)
}

fn model_option(options: Option<&Value>) -> Option<Map<String, Value>> {
    options?
        .as_array()?
        .iter()
        .filter_map(Value::as_object)
        .find(|o| text(o, "category").as_deref() == Some("model") || text(o, "id").as_deref() == Some("model"))
        .cloned()
}

fn values(option: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for entry in option.get("options").and_then(Value::as_array).into_iter().flatten() {
        let Some(item) = entry.as_object() else { continue };
        if let Some(value) = text(item, "value") {
            out.push(value);
        } else {
            let group = item.get("options").and_then(Value::as_array).into_iter().flatten();
            out.extend(group.filter_map(Value::as_object).filter_map(|o| text(o, "value")));
        }
    }
    out
}

fn long(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.parse().ok(),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

fn lock(state: &Mutex<AcpState>) -> std::sync::MutexGuard<'_, AcpState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn pump(process: Arc<ContainerProcess>, state: Arc<Mutex<AcpState>>, wake: Arc<Notify>) {
    if let Some(out) = process.stdout() {
        read_all(&process, &state, &wake, out).await;
    }
    lock(&state).ended = true;
    wake.notify_waiters();
}

async fn read_all(process: &ContainerProcess, state: &Mutex<AcpState>, wake: &Notify, out: tokio::io::DuplexStream) {
    let mut lines = Lines::bounded(out, MAX_OUTPUT);
    let mut size = 0usize;
    loop {
        let line = match lines.next().await {
            Ok(Some(line)) => line,
            Err(crate::providers::lines::Stop::TooLong) => {
                refuse(
                    state,
                    OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode wrote too much"),
                );
                break;
            }
            _ => break,
        };
        size += line.encode_utf16().count();
        if size > MAX_OUTPUT {
            refuse(
                state,
                OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode wrote too much"),
            );
            break;
        }
        if let Ok(Value::Object(message)) = serde_json::from_str::<Value>(&line) {
            handle(process, state, message).await;
        }
        wake.notify_waiters();
    }
}

fn refuse(state: &Mutex<AcpState>, failure: OpenCodeFailure) {
    let mut state = lock(state);
    if state.refused.is_none() {
        state.refused = Some(failure);
    }
}

impl Acp {
    pub(super) fn open(process: Arc<ContainerProcess>) -> Self {
        let acp = Self {
            process,
            state: Arc::default(),
            wake: Arc::new(Notify::new()),
        };
        drop(acp.process.stderr());
        let (process, state, wake) = (Arc::clone(&acp.process), Arc::clone(&acp.state), Arc::clone(&acp.wake));
        tokio::spawn(pump(process, state, wake));
        acp
    }

    async fn request(
        &self,
        method: &str,
        params: Value,
        until: Instant,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Map<String, Value>, OpenCodeFailure> {
        let id = {
            let mut state = lock(&self.state);
            state.next += 1;
            state.next - 1
        };
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        drop(self.process.write(format!("{message}\n").as_bytes()).await);
        loop {
            if let Some(done) = self.answered(id, method) {
                return done;
            }
            if stop() {
                self.cancel().await;
                return Err(OpenCodeFailure::new(
                    OpenCodeProblem::Cancelled,
                    "the task was cancelled",
                ));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(OpenCodeFailure::new(
                    OpenCodeProblem::Timeout,
                    "OpenCode did not answer in time",
                ));
            }
            let _ = tokio::time::timeout(left.min(Duration::from_millis(200)), self.wake.notified()).await;
        }
    }

    fn answered(&self, id: i64, method: &str) -> Option<Result<Map<String, Value>, OpenCodeFailure>> {
        let mut state = lock(&self.state);
        if let Some(refused) = &state.refused {
            return Some(Err(refused.clone()));
        }
        if let Some(reply) = state.replies.remove(&id) {
            if reply.get("error").is_some_and(Value::is_object) {
                return Some(Err(OpenCodeFailure::new(
                    OpenCodeProblem::Failed,
                    format!("OpenCode refused {method}"),
                )));
            }
            return Some(Ok(reply
                .get("result")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()));
        }
        if state.ended {
            return Some(Err(OpenCodeFailure::new(
                OpenCodeProblem::Failed,
                format!("OpenCode ended during {method}"),
            )));
        }
        None
    }

    async fn cancel(&self) {
        let session = lock(&self.state).session.clone();
        if let Some(session) = session {
            let message = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}});
            drop(self.process.write(format!("{message}\n").as_bytes()).await);
        }
    }

    pub(super) async fn ask(
        &self,
        model: &str,
        prompt: &str,
        seconds: u64,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<String, OpenCodeFailure> {
        lock(&self.state).pinned = Some(model.to_owned());
        let until = Instant::now() + Duration::from_secs(seconds);
        let initialize = json!({
            "protocolVersion": 1,
            "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
            "clientInfo": {"name": "wordperch", "version": "1"},
        });
        self.request("initialize", initialize, until, stop).await?;
        let opened = self
            .request("session/new", json!({"cwd": "/work", "mcpServers": []}), until, stop)
            .await?;
        let id = text(&opened, "sessionId")
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode opened no session"))?;
        lock(&self.state).session = Some(id.clone());
        let option = model_option(opened.get("configOptions"))
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Model, "the session has no model setting"))?;
        if text(&option, "currentValue").as_deref() != Some(model) || values(&option) != [model] {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Model,
                "the session is not on the one pinned model",
            ));
        }
        let start = lock(&self.state).updates.len();
        let params = json!({"sessionId": id, "prompt": [{"type": "text", "text": prompt}]});
        let result = self.request("session/prompt", params, until, stop).await?;
        let state = lock(&self.state);
        if let Some(refused) = &state.refused {
            return Err(refused.clone());
        }
        if text(&result, "stopReason").as_deref() != Some("end_turn") {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Failed,
                "the turn did not end normally",
            ));
        }
        Ok(state
            .updates
            .get(start.min(state.updates.len())..)
            .unwrap_or_default()
            .iter()
            .filter(|u| text(u, "sessionUpdate").as_deref() == Some("agent_message_chunk"))
            .filter_map(|u| u.get("content").and_then(Value::as_object))
            .filter(|c| text(c, "type").as_deref() == Some("text"))
            .filter_map(|c| text(c, "text"))
            .collect())
    }
}

pub(super) async fn handle(process: &ContainerProcess, state: &Mutex<AcpState>, message: Map<String, Value>) {
    let method = text(&message, "method");
    if let (Some(method), Some(id)) = (&method, message.get("id")) {
        let reply = if method == "session/request_permission" {
            let options = message
                .get("params")
                .and_then(|p| p.get("options"))
                .and_then(Value::as_array);
            let reject = options
                .into_iter()
                .flatten()
                .filter_map(Value::as_object)
                .find(|o| text(o, "kind").is_some_and(|k| k.starts_with("reject")))
                .and_then(|o| text(o, "optionId"));
            let outcome = match reject {
                Some(option) => json!({"outcome": "selected", "optionId": option}),
                None => json!({"outcome": "cancelled"}),
            };
            json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "refused by WordPerch"}})
        };
        drop(process.write(format!("{reply}\n").as_bytes()).await);
        refuse(
            state,
            OpenCodeFailure::new(OpenCodeProblem::Tool, "OpenCode asked for a tool or a file"),
        );
        return;
    }
    if method.as_deref() == Some("session/update") {
        let Some(update) = message
            .get("params")
            .and_then(|p| p.get("update"))
            .and_then(Value::as_object)
            .cloned()
        else {
            return;
        };
        match text(&update, "sessionUpdate").as_deref() {
            Some("tool_call" | "tool_call_update") => {
                refuse(
                    state,
                    OpenCodeFailure::new(OpenCodeProblem::Tool, "OpenCode used a tool"),
                );
            }
            Some("config_option_update") => {
                let current = model_option(update.get("configOptions")).and_then(|o| text(&o, "currentValue"));
                if current.is_some() && current != lock(state).pinned {
                    refuse(
                        state,
                        OpenCodeFailure::new(OpenCodeProblem::Model, "OpenCode switched models"),
                    );
                }
            }
            _ => {}
        }
        lock(state).updates.push(update);
        return;
    }
    if let Some(id) = long(message.get("id")) {
        lock(state).replies.insert(id, message);
    }
}
