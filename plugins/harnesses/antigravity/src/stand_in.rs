use serde_json::{Value, json};

pub(crate) const CHOSEN: &str = "sample-pro-high";
pub(crate) const FIRST: &str = "sample-flash";
pub(crate) const ANSWER: &str = "By the river.";
pub(crate) const HOLD: &str = "Take your time.";

#[derive(Debug, Clone)]
pub(crate) struct Pending {
    request: Value,
    call: Value,
    left: Vec<Value>,
}

#[derive(Debug, Clone)]
pub(crate) struct Agy {
    pub(crate) signed_in: bool,
    pub(crate) tool: Option<String>,
    pub(crate) unasked: bool,
    pub(crate) lazy: bool,
    pub(crate) answer: &'static str,
    pub(crate) ran: Vec<String>,
    pub(crate) eager: Option<Value>,
    pub(crate) pending: Option<Pending>,
    pub(crate) mode: &'static str,
    pub(crate) model: String,
    pub(crate) held: Option<Value>,
}

impl Default for Agy {
    fn default() -> Self {
        Self {
            signed_in: true,
            tool: None,
            unasked: false,
            lazy: false,
            answer: ANSWER,
            ran: Vec::new(),
            eager: None,
            pending: None,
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

fn with(call: &Value, fields: &Value) -> Value {
    let mut call = call.clone();
    if let (Some(call), Some(fields)) = (call.as_object_mut(), fields.as_object()) {
        call.extend(fields.clone());
    }
    call
}

fn own(tool: &str) -> Option<Value> {
    let input = match tool {
        "run_command" => {
            json!({"CommandLine": "Run mcp_wordperch_search_book", "WaitMsBeforeAsync": 2000, "toolSummary": "Search"})
        }
        "read_file" => json!({"Path": "/home/agent/.gemini/antigravity-cli/settings.json"}),
        _ => return None,
    };
    let (kind, title) = if tool == "read_file" {
        ("read", "File settings.json")
    } else {
        ("execute", "Run mcp_wordperch_search_book")
    };
    Some(json!({"name": tool, "args": input, "kind": kind, "title": title, "rawInput": input}))
}

impl Agy {
    fn call(&self, tool: &str) -> Value {
        let call = own(tool).unwrap_or_else(|| {
            if self.eager.is_some() && !self.lazy {
                let input = json!({"query": "key", "toolSummary": "Book search"});
                let name = format!("mcp_wordperch_{tool}");
                let title = format!("Run {name}");
                return json!({"name": name, "args": input, "kind": "other", "title": title, "rawInput": input});
            }
            let input = json!({"Arguments": {"query": "key"}, "ServerName": "wordperch", "ToolName": tool});
            let title = format!("MCP Tool {tool}");
            json!({"name": "call_mcp_tool", "args": input, "kind": "execute", "title": title, "rawInput": input})
        });
        with(&call, &json!({"toolCallId": "8ced3896"}))
    }

    fn step(kind: &str, call: &Value, fields: &Value) -> Value {
        update(&with(&with(call, &json!({"sessionUpdate": kind})), fields))
    }

    fn ran(&mut self, call: &Value) -> [Value; 2] {
        self.ran.push(call["name"].as_str().unwrap_or_default().to_owned());
        let result = json!({"status": "completed", "rawOutput": "Found.",
            "content": [{"type": "content", "content": {"type": "text", "text": "Found."}}]});
        [
            Self::step("tool_call_update", call, &json!({"status": "in_progress"})),
            Self::step("tool_call_update", call, &result),
        ]
    }

    fn told(&mut self, asked: &Value) -> Vec<Value> {
        let Some(Pending { call, mut left, .. }) = self.pending.take_if(|pending| pending.request == asked["id"])
        else {
            return Vec::new();
        };
        let mut said = if asked.pointer("/result/outcome/optionId") == Some(&json!("allow")) {
            self.ran(&call).to_vec()
        } else {
            let denied = "user denied permission. Do not attempt to circumvent this denial.";
            vec![Self::step(
                "tool_call_update",
                &call,
                &json!({"status": "failed", "rawOutput": denied}),
            )]
        };
        said.append(&mut left);
        said
    }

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
            self.answer.to_owned()
        };
        let mut said = vec![chunk("agent_thought_chunk", "The passage names a river.")];
        let left = vec![
            chunk("agent_message_chunk", &text),
            json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}),
        ];
        let Some(tool) = self.tool.clone() else {
            said.extend(left);
            return said;
        };
        let call = self.call(&tool);
        said.push(Self::step("tool_call", &call, &json!({"status": "pending"})));
        if self.unasked {
            said.extend(self.ran(&call));
            said.extend(left);
            return said;
        }
        let asking = json!({"sessionUpdate": "tool_call", "status": "pending"});
        said.push(
            json!({"jsonrpc": "2.0", "id": "1", "method": "session/request_permission", "params": {
            "sessionId": "s-5eedc000", "toolCall": with(&call, &asking), "options": [
                {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                {"optionId": "deny", "name": "Deny", "kind": "reject_once"}]}}),
        );
        self.pending = Some(Pending {
            request: json!("1"),
            call,
            left,
        });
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
            Some("session/new") => {
                let eager = asked.pointer("/params/_meta/antigravity/eagerMcpServers");
                self.eager = eager.filter(|eager| **eager == json!(["wordperch"])).cloned();
                reply(json!({"sessionId": "s-5eedc000", "configOptions": self.options()}))
            }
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
            Some(_) => Vec::new(),
            None => self.told(&asked),
        }
    }
}
