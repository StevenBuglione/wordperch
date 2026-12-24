use serde_json::{Map, Value, json};

use crate::{
    Failure, Input, Model, Operation, OperationKind, Output, Problem, Replies, Support, Task, Tools, Translator, form,
    tools::Called,
};

const TASKS: [&str; 6] = ["explain", "ask", "quiz", "recap", "xray", "word"];
const REFUSED: i64 = -32601;
const SIGNED_OUT: i64 = -32000;
const ASKS: &str = "session/request_permission";
const UNNAMED: &str = "other";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverProtocol {
    pub vendor: &'static str,
    pub modes: &'static [&'static str],
    pub own_tools: &'static [&'static str],
}

#[derive(Debug)]
struct Use {
    call: String,
    anothers: Option<&'static str>,
}

impl OverProtocol {
    fn named(self, called: Called<'_>) -> &'static str {
        let Called::Another(name) = called else {
            return UNNAMED;
        };
        let mut known = self.own_tools.iter().copied();
        known.find(|known| *known == name).unwrap_or(UNNAMED)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Initialize,
    Open,
    Choose,
    Prompt,
}

impl Step {
    const fn id(self) -> i64 {
        match self {
            Self::Initialize => 0,
            Self::Open => 1,
            Self::Prompt => 2,
            Self::Choose => 3,
        }
    }

    const fn method(self) -> &'static str {
        match self {
            Self::Initialize => "initialize",
            Self::Open => "session/new",
            Self::Choose => "session/set_config_option",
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
    calls: Vec<Use>,
    kept_from: Option<&'static str>,
    over: Option<OverProtocol>,
    instructions: Option<String>,
    listing: bool,
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    fields.get(name)?.as_str()
}

fn model_option(options: Option<&Value>) -> Option<&Map<String, Value>> {
    let mut options = options?.as_array()?.iter().filter_map(Value::as_object);
    options.find(|option| text(option, "category") == Some("model") || text(option, "id") == Some("model"))
}

fn listed(option: &Map<String, Value>) -> Vec<Model> {
    let entries = option.get("options").and_then(Value::as_array).into_iter().flatten();
    let models = entries.filter_map(Value::as_object).flat_map(|entry| {
        let group = entry.get("options").and_then(Value::as_array);
        group.map_or_else(
            || vec![entry],
            |group| group.iter().filter_map(Value::as_object).collect(),
        )
    });
    models
        .filter_map(|entry| {
            let id = text(entry, "value").filter(|id| !id.is_empty())?;
            let label = text(entry, "name").filter(|name| !name.trim().is_empty()).unwrap_or(id);
            Some(Model {
                id: id.to_owned(),
                label: label.to_owned(),
                about: text(entry, "description").map(str::to_owned),
                context: None,
                reasoning: false,
                images: false,
            })
        })
        .collect()
}

fn mode(result: &Map<String, Value>) -> Option<&str> {
    let modes = result.get("modes").and_then(|modes| modes.get("currentModeId"));
    let options = result
        .get("configOptions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let mut options = options.filter_map(Value::as_object);
    let option = options.find(|option| text(option, "category") == Some("mode") || text(option, "id") == Some("mode"));
    modes
        .and_then(Value::as_str)
        .or_else(|| option.and_then(|option| text(option, "currentValue")))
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
        Ok(Self::begin(task, None, false, replies))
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
    pub fn over_the_protocol(operation: Operation, over: OverProtocol, replies: &mut Replies) -> Result<Self, Failure> {
        match operation {
            Operation::Task(task) => Ok(Self::begin(task, Some(over), false, replies)),
            Operation::Models(_) => Ok(Self::begin(nothing(), Some(over), true, replies)),
            Operation::Account | Operation::Conversation(_) => {
                Err(Problem::Unsupported.because("only answers tasks and lists models"))
            }
        }
    }

    fn begin(task: Task, over: Option<OverProtocol>, listing: bool, replies: &mut Replies) -> Self {
        let instructions = over.map(|_| told(&task)).filter(|told| !told.is_empty());
        let acp = Self {
            step: Step::Initialize,
            prompt: task.prompt,
            model: task.model,
            session: None,
            answer: String::new(),
            stopping: false,
            tools: task.tools,
            calls: Vec::new(),
            kept_from: None,
            over,
            instructions,
            listing,
        };
        acp.ask(
            &json!({
                "protocolVersion": 1,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "wordperch", "version": "1"},
            }),
            replies,
        );
        acp
    }

    fn ask(&self, params: &Value, replies: &mut Replies) {
        let (id, method) = (self.step.id(), self.step.method());
        replies.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    fn message(&mut self, message: &Map<String, Value>, replies: &mut Replies) {
        let method = text(message, "method");
        match (method, message.get("id")) {
            (Some(method), Some(id)) => self.asked(method, id, message, replies),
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
                let settled = self.over.is_none() || self.step == Step::Prompt;
                if settled && now.is_some() && self.model.is_some() && now != self.model.as_deref() {
                    replies.fail(Problem::NotAllowed.because("switched models"));
                }
            }
            Some("current_mode_update") => {
                if self.unsafe_mode(text(update, "currentModeId")) {
                    replies.fail(Problem::NotAllowed.because("switched modes"));
                }
            }
            Some("agent_message_chunk") if self.speaks() => {
                if let Some(piece) = piece(update) {
                    self.answer.push_str(piece);
                    replies.answer(1, piece, false);
                }
            }
            Some("agent_thought_chunk") if self.speaks() => {
                if let Some(piece) = piece(update) {
                    replies.reasoning(piece, false);
                }
            }
            _ => {}
        }
    }

    fn asked(&mut self, method: &str, id: &Value, message: &Map<String, Value>, replies: &mut Replies) {
        let Some(over) = self.over else {
            replies.send(&answered(id, refusal(method, message)));
            return replies
                .fail(Problem::NotAllowed.because(format!("asked for a tool or a file: {}", form(&[method]))));
        };
        let params = message.get("params").and_then(Value::as_object);
        let call = params.and_then(|params| params.get("toolCall")?.as_object());
        let once = (method == ASKS && self.speaks()).then(|| once(message)).flatten();
        match (call.map_or(Called::Unsaid, |call| self.tools.called(call)), once) {
            (Called::Ours(_), Some(once)) if !call.is_some_and(|call| self.is_anothers(call)) => {
                replies.send(&answered(id, selected(once)));
            }
            (called, _) => {
                self.kept_from = Some(over.named(called));
                replies.send(&answered(id, refusal(method, message)));
            }
        }
    }

    fn is_anothers(&self, call: &Map<String, Value>) -> bool {
        let id = text(call, "toolCallId").unwrap_or_default();
        self.calls
            .iter()
            .any(|known| known.call == id && known.anothers.is_some())
    }

    fn tool(&mut self, update: &Map<String, Value>, replies: &mut Replies) {
        match self.over {
            Some(over) => self.identified(over, update, replies),
            None => self.titled(update, replies),
        }
    }

    fn identified(&mut self, over: OverProtocol, update: &Map<String, Value>, replies: &mut Replies) {
        let call = text(update, "toolCallId").unwrap_or_default();
        let completed = text(update, "status") == Some("completed");
        let known = self.calls.iter().position(|known| known.call == call);
        let before = known.and_then(|at| self.calls.get(at)).map(|known| known.anothers);
        let called = self.tools.called(update);
        let anothers = match (before, called) {
            (Some(anothers), Called::Unsaid) => anothers,
            (None, Called::Unsaid) if !completed => return,
            (None | Some(None), Called::Ours(_)) if !call.is_empty() => None,
            (Some(Some(named)), Called::Ours(_)) => Some(named),
            (_, Called::Unsaid | Called::Ours(_) | Called::Another(_)) => Some(over.named(called)),
        };
        match (before, called) {
            (None, Called::Ours(name)) if anothers.is_none() && !self.stopping => replies.used_tool(name),
            _ => {}
        }
        match known.and_then(|at| self.calls.get_mut(at)) {
            Some(known) => known.anothers = anothers,
            None => self.calls.push(Use {
                call: call.to_owned(),
                anothers,
            }),
        }
        let Some(named) = anothers else {
            return;
        };
        self.kept_from = Some(named);
        if completed {
            replies.fail(Problem::NotAllowed.because(format!("used a tool that isn't WordPerch's: {named}")));
        }
    }

    fn titled(&mut self, update: &Map<String, Value>, replies: &mut Replies) {
        let call = text(update, "toolCallId").unwrap_or_default();
        if self.calls.iter().any(|known| known.call == call) {
            return;
        }
        match text(update, "title").and_then(|title| self.tools.known(title)) {
            Some(name) if !call.is_empty() => {
                if !self.stopping {
                    replies.used_tool(name);
                }
                self.calls.push(Use {
                    call: call.to_owned(),
                    anothers: None,
                });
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
        if let Some(error) = message.get("error").and_then(Value::as_object) {
            if error.get("code").and_then(Value::as_i64) == Some(SIGNED_OUT) {
                return replies.fail(Problem::SignedOut.because("needs you to sign in again"));
            }
            return replies.fail(Problem::Failed.because(format!("refused {}", self.step.method())));
        }
        let empty = Map::new();
        let result = message.get("result").and_then(Value::as_object).unwrap_or(&empty);
        match self.step {
            Step::Initialize => {
                self.step = Step::Open;
                if self.listing {
                    return self.ask(&json!({"cwd": "/work", "mcpServers": []}), replies);
                }
                let Tools { server, url, token, .. } = &self.tools;
                let authorization = json!({"name": "Authorization", "value": format!("Bearer {token}")});
                let connected = json!({"type": "http", "name": server, "url": url, "headers": [authorization]});
                let mut session = json!({"cwd": "/work", "mcpServers": [connected]});
                if let (Some(over), Some(fields)) = (self.over, session.as_object_mut()) {
                    let early = json!({"eagerMcpServers": [server]});
                    fields.insert("_meta".to_owned(), json!({ over.vendor: early }));
                }
                self.ask(&session, replies);
            }
            Step::Open if self.listing => {
                let models = model_option(result.get("configOptions")).map_or_else(Vec::new, listed);
                replies.push(Output::Models(models));
                replies.finish("");
            }
            Step::Open | Step::Choose => match self.settled(result) {
                Ok((step, params)) => {
                    self.step = step;
                    self.ask(&params, replies);
                }
                Err(failure) => replies.fail(failure),
            },
            Step::Prompt if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Step::Prompt
                if text(result, "stopReason") == Some("end_turn")
                    && self.answer.trim().is_empty()
                    && self.kept_from.is_some() =>
            {
                let named = self.kept_from.unwrap_or(UNNAMED);
                replies.fail(Problem::NotAllowed.because(format!("only tried a tool that isn't WordPerch's: {named}")));
            }
            Step::Prompt if text(result, "stopReason") == Some("end_turn") => {
                replies.finish(std::mem::take(&mut self.answer));
            }
            Step::Prompt => replies.fail(Problem::Failed.because("didn't end its answer normally")),
        }
    }

    fn speaks(&self) -> bool {
        self.step == Step::Prompt && !self.stopping
    }

    fn unsafe_mode(&self, mode: Option<&str>) -> bool {
        self.over
            .is_some_and(|over| mode.is_none_or(|mode| !over.modes.contains(&mode)))
    }

    fn model_to_set(&self, result: &Map<String, Value>) -> Result<Option<String>, Failure> {
        let Some(model) = self.model.as_deref() else {
            return Ok(None);
        };
        let option = model_option(result.get("configOptions"))
            .ok_or_else(|| Problem::NotAllowed.because("has no model setting"))?;
        let (current, known) = (text(option, "currentValue") == Some(model), offered(option));
        match &self.over {
            None if current && known == [model] => Ok(None),
            None => Err(Problem::NotAllowed.because("isn't on the one model WordPerch chose")),
            Some(_) if !known.contains(&model) => {
                Err(Problem::Unsupported.because("no longer offers the chosen model"))
            }
            Some(_) if current => Ok(None),
            Some(_) if self.step == Step::Choose => {
                Err(Problem::NotAllowed.because("didn't change to the chosen model"))
            }
            Some(_) => Ok(Some(text(option, "id").unwrap_or("model").to_owned())),
        }
    }

    fn settled(&mut self, result: &Map<String, Value>) -> Result<(Step, Value), Failure> {
        if self.step == Step::Open {
            let session = text(result, "sessionId").ok_or_else(|| Problem::Failed.because("opened no session"))?;
            self.session = Some(session.to_owned());
        }
        let session = self.session.as_deref().unwrap_or_default();
        if self.unsafe_mode(mode(result)) {
            return Err(Problem::NotAllowed.because("isn't in a mode that asks before it acts"));
        }
        if let Some(setting) = self.model_to_set(result)? {
            let params = json!({"sessionId": session, "configId": setting, "value": self.model});
            return Ok((Step::Choose, params));
        }
        let texts = self.instructions.iter().chain([&self.prompt]);
        let prompt: Vec<Value> = texts.map(|text| json!({"type": "text", "text": text})).collect();
        Ok((Step::Prompt, json!({"sessionId": session, "prompt": prompt})))
    }
}

fn nothing() -> Task {
    Task {
        name: String::new(),
        instructions: String::new(),
        prompt: String::new(),
        images: Vec::new(),
        schema: None,
        model: None,
        program_version: String::new(),
        tools: Tools {
            server: String::new(),
            url: String::new(),
            token: String::new(),
            names: Vec::new(),
        },
    }
}

fn told(task: &Task) -> String {
    let shaped = task.schema.as_ref().map(|schema| {
        format!("Answer with one JSON object that fits this JSON Schema, and nothing before or after it:\n{schema}")
    });
    let parts = [Some(task.instructions.clone()), shaped].into_iter().flatten();
    parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn piece(update: &Map<String, Value>) -> Option<&str> {
    let content = update.get("content")?.as_object()?;
    (text(content, "type") == Some("text")).then(|| text(content, "text"))?
}

fn options<'a>(message: &'a Map<String, Value>, kinds: impl Fn(&str) -> bool + 'a) -> impl Iterator<Item = &'a str> {
    let options = message.get("params").and_then(|params| params.get("options"));
    let options = options.and_then(Value::as_array).into_iter().flatten();
    let fitting = options.filter(move |option| option.get("kind").and_then(Value::as_str).is_some_and(&kinds));
    fitting.filter_map(|option| option.get("optionId")?.as_str())
}

fn once(message: &Map<String, Value>) -> Option<&str> {
    let mut offered = options(message, |kind| kind == "allow_once");
    offered.next().filter(|_| offered.next().is_none())
}

fn selected(option: &str) -> (&'static str, Value) {
    (
        "result",
        json!({"outcome": {"outcome": "selected", "optionId": option}}),
    )
}

fn refusal(method: &str, message: &Map<String, Value>) -> (&'static str, Value) {
    if method != ASKS {
        return ("error", json!({"code": REFUSED, "message": "refused by WordPerch"}));
    }
    options(message, |kind| kind.starts_with("reject"))
        .next()
        .map_or_else(|| ("result", json!({"outcome": {"outcome": "cancelled"}})), selected)
}

fn answered(id: &Value, (field, body): (&str, Value)) -> Value {
    json!({"jsonrpc": "2.0", "id": id, field: body})
}
