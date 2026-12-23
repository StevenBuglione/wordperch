use serde_json::{Map, Value, json};

use crate::{Failure, Input, Operation, OperationKind, Problem, Replies, Support, Tools, Translator};

const TASKS: [&str; 6] = ["explain", "ask", "quiz", "recap", "xray", "word"];
const REFUSED: i64 = -32601;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Initialize,
    Open,
    Prompt,
}

impl Step {
    const fn id(self) -> i64 {
        match self {
            Self::Initialize => 0,
            Self::Open => 1,
            Self::Prompt => 2,
        }
    }

    const fn method(self) -> &'static str {
        match self {
            Self::Initialize => "initialize",
            Self::Open => "session/new",
            Self::Prompt => "session/prompt",
        }
    }
}

#[derive(Debug)]
pub struct Acp {
    step: Step,
    prompt: String,
    model: Option<String>,
    session: Option<String>,
    answer: String,
    stopping: bool,
    tools: Tools,
    calls: Vec<String>,
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    fields.get(name)?.as_str()
}

fn model_option(options: Option<&Value>) -> Option<&Map<String, Value>> {
    let mut options = options?.as_array()?.iter().filter_map(Value::as_object);
    options.find(|option| text(option, "category") == Some("model") || text(option, "id") == Some("model"))
}

fn offered(option: &Map<String, Value>) -> Vec<&str> {
    let mut models = Vec::new();
    for entry in option.get("options").and_then(Value::as_array).into_iter().flatten() {
        let Some(entry) = entry.as_object() else { continue };
        if let Some(value) = text(entry, "value") {
            models.push(value);
            continue;
        }
        let group = entry.get("options").and_then(Value::as_array).into_iter().flatten();
        models.extend(group.filter_map(|model| model.get("value")?.as_str()));
    }
    models
}

impl Translator for Acp {
    fn support() -> Support {
        Support {
            revision: crate::REVISION,
            operations: vec![OperationKind::Task],
            tasks: TASKS.map(str::to_owned).to_vec(),
            streaming: true,
            reasoning: true,
            chooses_model: true,
            images: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        let Operation::Task(task) = operation else {
            return Err(Problem::Unsupported.because("only answers tasks"));
        };
        let acp = Self {
            step: Step::Initialize,
            prompt: task.prompt,
            model: task.model,
            session: None,
            answer: String::new(),
            stopping: false,
            tools: task.tools,
            calls: Vec::new(),
        };
        acp.ask(
            &json!({
                "protocolVersion": 1,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "wordperch", "version": "1"},
            }),
            replies,
        );
        Ok(acp)
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => {
                if let Ok(Value::Object(message)) = serde_json::from_str(&line) {
                    self.message(&message, replies);
                }
            }
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => {
                replies.fail(Problem::Failed.because(format!("ended during {}", self.step.method())));
            }
            Input::Stop => {
                self.stopping = true;
                match &self.session {
                    Some(session) => replies
                        .send(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}})),
                    None => replies.fail(Problem::Cancelled.because("was stopped")),
                }
            }
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }
}

impl Acp {
    fn ask(&self, params: &Value, replies: &mut Replies) {
        let (id, method) = (self.step.id(), self.step.method());
        replies.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    fn message(&mut self, message: &Map<String, Value>, replies: &mut Replies) {
        let method = text(message, "method");
        match (method, message.get("id")) {
            (Some(method), Some(id)) => refuse(method, id, message, replies),
            (Some("session/update"), None) => {
                let update = message.get("params").and_then(|params| params.get("update"));
                if let Some(update) = update.and_then(Value::as_object) {
                    self.update(update, replies);
                }
            }
            (Some(_), None) => {}
            (None, _) => self.reply(message, replies),
        }
    }

    fn update(&mut self, update: &Map<String, Value>, replies: &mut Replies) {
        match text(update, "sessionUpdate") {
            Some("tool_call" | "tool_call_update") => self.tool(update, replies),
            Some("config_option_update") => {
                let now = model_option(update.get("configOptions")).and_then(|option| text(option, "currentValue"));
                if now.is_some() && self.model.is_some() && now != self.model.as_deref() {
                    replies.fail(Problem::NotAllowed.because("switched models"));
                }
            }
            Some("agent_message_chunk") if self.step == Step::Prompt => {
                if let Some(piece) = piece(update) {
                    self.answer.push_str(piece);
                    replies.answer(1, piece, false);
                }
            }
            Some("agent_thought_chunk") if self.step == Step::Prompt => {
                if let Some(piece) = piece(update) {
                    replies.reasoning(piece, false);
                }
            }
            _ => {}
        }
    }

    fn tool(&mut self, update: &Map<String, Value>, replies: &mut Replies) {
        let call = text(update, "toolCallId").unwrap_or_default();
        if self.calls.iter().any(|known| known == call) {
            return;
        }
        match text(update, "title").and_then(|title| self.tools.known(title)) {
            Some(name) if !call.is_empty() => {
                replies.used_tool(name);
                self.calls.push(call.to_owned());
            }
            _ => replies.fail(Problem::NotAllowed.because("used a tool that isn't WordPerch's")),
        }
    }

    fn reply(&mut self, message: &Map<String, Value>, replies: &mut Replies) {
        let id = message.get("id");
        let answered = id
            .and_then(Value::as_i64)
            .or_else(|| id.and_then(Value::as_str)?.parse().ok());
        if answered != Some(self.step.id()) {
            return;
        }
        if message.get("error").is_some_and(Value::is_object) {
            return replies.fail(Problem::Failed.because(format!("refused {}", self.step.method())));
        }
        let empty = Map::new();
        let result = message.get("result").and_then(Value::as_object).unwrap_or(&empty);
        match self.step {
            Step::Initialize => {
                self.step = Step::Open;
                let Tools { server, url, token, .. } = &self.tools;
                let authorization = json!({"name": "Authorization", "value": format!("Bearer {token}")});
                let connected = json!({"type": "http", "name": server, "url": url, "headers": [authorization]});
                self.ask(&json!({"cwd": "/work", "mcpServers": [connected]}), replies);
            }
            Step::Open => match self.opened(result) {
                Ok(params) => {
                    self.step = Step::Prompt;
                    self.ask(&params, replies);
                }
                Err(failure) => replies.fail(failure),
            },
            Step::Prompt if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Step::Prompt if text(result, "stopReason") == Some("end_turn") => {
                replies.finish(std::mem::take(&mut self.answer));
            }
            Step::Prompt => replies.fail(Problem::Failed.because("didn't end its answer normally")),
        }
    }

    fn opened(&mut self, result: &Map<String, Value>) -> Result<Value, Failure> {
        let session = text(result, "sessionId").ok_or_else(|| Problem::Failed.because("opened no session"))?;
        if let Some(model) = &self.model {
            let option = model_option(result.get("configOptions"))
                .ok_or_else(|| Problem::NotAllowed.because("has no model setting"))?;
            if text(option, "currentValue") != Some(model) || offered(option) != [model] {
                return Err(Problem::NotAllowed.because("isn't on the one model WordPerch chose"));
            }
        }
        self.session = Some(session.to_owned());
        Ok(json!({"sessionId": session, "prompt": [{"type": "text", "text": self.prompt}]}))
    }
}

fn piece(update: &Map<String, Value>) -> Option<&str> {
    let content = update.get("content")?.as_object()?;
    (text(content, "type") == Some("text")).then(|| text(content, "text"))?
}

fn refuse(method: &str, id: &Value, message: &Map<String, Value>, replies: &mut Replies) {
    let mut reply = json!({"jsonrpc": "2.0", "id": id});
    let (field, body) = if method == "session/request_permission" {
        let options = message.get("params").and_then(|params| params.get("options"));
        let mut options = options.and_then(Value::as_array).into_iter().flatten();
        let reject = options.find(|option| {
            let kind = option.get("kind").and_then(Value::as_str);
            kind.is_some_and(|kind| kind.starts_with("reject"))
        });
        let outcome = match reject.and_then(|option| option.get("optionId")) {
            Some(option) => json!({"outcome": "selected", "optionId": option}),
            None => json!({"outcome": "cancelled"}),
        };
        ("result", json!({"outcome": outcome}))
    } else {
        ("error", json!({"code": REFUSED, "message": "refused by WordPerch"}))
    };
    if let Some(fields) = reply.as_object_mut() {
        fields.insert(field.to_owned(), body);
    }
    replies.send(&reply);
    replies.fail(Problem::NotAllowed.because("asked for a tool or a file"));
}
