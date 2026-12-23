use serde_json::{Value, json};

pub(crate) const CHOSEN: &str = "sample-pro-high";
pub(crate) const FIRST: &str = "sample-flash";
pub(crate) const ANSWER: &str = "By the river.";
pub(crate) const HOLD: &str = "Take your time.";

#[derive(Debug, Clone)]
pub(crate) struct Agy {
    pub(crate) signed_in: bool,
    pub(crate) tool: Option<String>,
    pub(crate) mode: &'static str,
    pub(crate) model: String,
    pub(crate) held: Option<Value>,
}

impl Default for Agy {
    fn default() -> Self {
        Self {
            signed_in: true,
            tool: None,
            mode: "default",
            model: FIRST.to_owned(),
            held: None,
        }
    }
}

fn update(update: &Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-5eedc000", "update": update}})
}

fn chunk(kind: &str, text: &str) -> Value {
    update(&json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}}))
}

fn title(tool: &str) -> String {
    if tool == "run_command" {
        tool.to_owned()
    } else {
        format!("mcp_wordperch_{tool}")
    }
}

impl Agy {
    fn options(&self) -> Value {
        json!([
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": self.mode,
             "options": [{"value": "default", "name": "Default"}, {"value": "auto", "name": "Auto"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": self.model,
             "options": [
                {"value": FIRST, "name": "Sample Flash"},
                {"value": CHOSEN, "name": "Sample Pro (High)", "description": "Thinks longer"}]},
        ])
    }

    fn answer(&mut self, id: &Value, sent: &str) -> Vec<Value> {
        if sent.contains(HOLD) {
            self.held = Some(id.clone());
            return vec![chunk("agent_message_chunk", "By ")];
        }
        let text = if sent.contains("JSON Schema") {
            json!({"meaning": "She hid it.", "evidence": "Mara left the key"}).to_string()
        } else {
            ANSWER.to_owned()
        };
        let called = self.tool.iter().flat_map(|tool| {
            let call = |kind: &str, status: &str| {
                update(&json!({"sessionUpdate": kind, "toolCallId": "t1", "title": title(tool), "status": status}))
            };
            [call("tool_call", "pending"), call("tool_call_update", "completed")]
        });
        let mut said = vec![chunk("agent_thought_chunk", "The passage names a river.")];
        said.extend(called);
        said.push(chunk("agent_message_chunk", &text));
        said.push(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
        said
    }

    pub(crate) fn read(&mut self, line: &str) -> Vec<Value> {
        let asked: Value = serde_json::from_str(line).unwrap_or_default();
        let id = asked.get("id").cloned().unwrap_or_default();
        let reply = |result: Value| vec![json!({"jsonrpc": "2.0", "id": id, "result": result})];
        match asked.get("method").and_then(Value::as_str) {
            Some("initialize") => reply(json!({"protocolVersion": 1,
                "agentInfo": {"name": "Antigravity ACP Server", "version": "1.5.29"},
                "agentCapabilities": {"mcpCapabilities": {"http": true}},
                "authMethods": [{"id": "oauth-personal", "name": "Sign in with Google"}]})),
            Some("session/new") if !self.signed_in => {
                vec![
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}}),
                ]
            }
            Some("session/new") => reply(json!({"sessionId": "s-5eedc000", "configOptions": self.options()})),
            Some("session/set_config_option") => {
                let picked = asked.pointer("/params/value").and_then(Value::as_str);
                picked.unwrap_or_default().clone_into(&mut self.model);
                reply(json!({"configOptions": self.options()}))
            }
            Some("session/prompt") => {
                let sent = asked.pointer("/params/prompt").map(ToString::to_string);
                self.answer(&id, &sent.unwrap_or_default())
            }
            Some("session/cancel") => {
                let held = self.held.take().into_iter();
                held.map(|id| json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}))
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}
