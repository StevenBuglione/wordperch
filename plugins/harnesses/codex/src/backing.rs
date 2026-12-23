use std::borrow::Cow;

use serde_json::{Map, Value, json};
use wordperch_harness::{
    AgentWork, Conversation, EarlierMessage, Output, Piece, Problem, Speaker, Tools, Usage, WorkState, form,
};

const PAST: &str =
    "What follows was said earlier in this conversation. It is the past, for you to know. Don't answer it.";
const DID: &str = "What the reader just did on the screen, for you to know. Don't answer it: ";
const NOW: &str = "That was the past. What the reader says from here on is new.";

const LIVE: &str = "The reader is now talking with you aloud, and a voice says your answers for you. Your own instructions already hold everything about this conversation: follow them.";

type Wrong = (Problem, Cow<'static, str>);

#[derive(Debug, Default)]
struct Turn {
    id: String,
    calls: Vec<String>,
    early: bool,
    thinking: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct Spent {
    input: u64,
    output: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Told {
    pub(crate) outputs: Vec<Output>,
    pub(crate) unwanted: Option<String>,
    pub(crate) forgot: bool,
}

#[derive(Debug)]
pub(crate) struct Backing {
    tools: Tools,
    earlier: Vec<EarlierMessage>,
    turn: Option<Turn>,
    spent: Spent,
    reported: Spent,
    forgot: bool,
    held: bool,
    owed: bool,
    ended: Option<String>,
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> &'a str {
    fields.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn message(role: &str, kind: &str, text: &str) -> Value {
    json!({"type": "message", "role": role, "content": [{"type": kind, "text": text}]})
}

impl Backing {
    pub(crate) fn new(asked: &Conversation) -> Self {
        Self {
            tools: asked.tools.clone(),
            earlier: asked.earlier.clone(),
            turn: None,
            spent: Spent::default(),
            reported: Spent::default(),
            forgot: false,
            held: false,
            owed: false,
            ended: None,
        }
    }

    pub(crate) const fn works(&self) -> bool {
        !self.tools.names.is_empty()
    }

    pub(crate) fn hand_off(&self) -> Value {
        if self.works() {
            json!({"clientManagedHandoffs": false, "codexResponseHandoffMode": "commentary",
                "delegationAckFiller": true, "realtimeStartInstructions": LIVE})
        } else {
            json!({"clientManagedHandoffs": true, "delegationAckFiller": false})
        }
    }

    pub(crate) fn earlier(&self) -> Option<Vec<Value>> {
        if !self.works() || self.earlier.is_empty() {
            return None;
        }
        let said = self.earlier.iter().map(|one| match one.speaker {
            Speaker::Reader => message("user", "input_text", &one.text),
            Speaker::Agent => message("assistant", "output_text", &one.text),
        });
        let before = [message("developer", "input_text", PAST)];
        let after = [message("developer", "input_text", NOW)];
        Some(before.into_iter().chain(said).chain(after).collect())
    }

    pub(crate) fn did(what: &str) -> Vec<Value> {
        vec![message("developer", "input_text", &format!("{DID}{what}"))]
    }

    pub(crate) fn asked(&mut self) -> Option<String> {
        self.held = false;
        if let Some(turn) = self.turn.as_mut().filter(|turn| turn.early) {
            turn.early = false;
            return None;
        }
        self.owed = true;
        self.end()
    }

    pub(crate) fn stop(&mut self) -> Option<String> {
        self.held = true;
        self.owed = false;
        self.end()
    }

    fn end(&mut self) -> Option<String> {
        let id = self.turn.take()?.id;
        self.ended = Some(id.clone());
        Some(id)
    }

    pub(crate) fn told(&mut self, method: &str, params: &Map<String, Value>) -> Result<Told, Wrong> {
        match method {
            "turn/started" => Ok(self.started(params)),
            "turn/completed" => Ok(self.completed(params)),
            "thread/tokenUsage/updated" => {
                self.counted(params);
                Ok(Told::default())
            }
            "item/reasoning/summaryTextDelta" => Ok(self.thought(params)),
            "item/reasoning/summaryPartAdded" => Ok(self.paused(params)),
            "item/started" | "item/completed" if self.works() => self.item(method, params),
            _ => Ok(Told::default()),
        }
    }

    fn started(&mut self, params: &Map<String, Value>) -> Told {
        let id = params
            .get("turn")
            .and_then(Value::as_object)
            .map(|turn| text(turn, "id"));
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Told::default();
        };
        if !self.works() || std::mem::take(&mut self.held) {
            return Told {
                unwanted: Some(id.to_owned()),
                ..Told::default()
            };
        }
        self.turn = Some(Turn {
            id: id.to_owned(),
            calls: Vec::new(),
            early: !std::mem::take(&mut self.owed),
            thinking: false,
        });
        Told {
            outputs: vec![work(id, WorkState::Started)],
            ..Told::default()
        }
    }

    fn completed(&mut self, params: &Map<String, Value>) -> Told {
        let Some(over) = params.get("turn").and_then(Value::as_object) else {
            return Told::default();
        };
        let id = text(over, "id");
        let ended = self.ended.take_if(|ended| ended == id).is_some();
        if self.turn.take_if(|turn| turn.id == id).is_none() && !ended {
            return Told::default();
        }
        let state = match text(over, "status") {
            "completed" => WorkState::Finished,
            "interrupted" => WorkState::Stopped,
            _ => WorkState::Failed,
        };
        let usage = Usage {
            model: None,
            input_units: self.spent.input.checked_sub(self.reported.input),
            output_units: self.spent.output.checked_sub(self.reported.output),
        };
        self.reported = self.spent;
        Told {
            outputs: std::iter::once(Output::Usage(usage))
                .chain((!ended).then(|| work(id, state)))
                .collect(),
            forgot: std::mem::take(&mut self.forgot),
            ..Told::default()
        }
    }

    fn counted(&mut self, params: &Map<String, Value>) {
        let total = params.get("tokenUsage").and_then(|usage| usage.get("total"));
        let units = |name: &str| total.and_then(|total| total.get(name)?.as_u64());
        if let (Some(input), Some(output)) = (units("inputTokens"), units("outputTokens")) {
            self.spent = Spent { input, output };
        }
    }

    fn current(&mut self, params: &Map<String, Value>) -> Option<&mut Turn> {
        self.turn.as_mut().filter(|turn| turn.id == text(params, "turnId"))
    }

    fn thought(&mut self, params: &Map<String, Value>) -> Told {
        let words = text(params, "delta");
        let Some(turn) = self.current(params).filter(|_| !words.is_empty()) else {
            return Told::default();
        };
        turn.thinking = true;
        Told {
            outputs: vec![reasoning(words, false)],
            ..Told::default()
        }
    }

    fn paused(&mut self, params: &Map<String, Value>) -> Told {
        let thinking = self.current(params).map(|turn| std::mem::take(&mut turn.thinking));
        Told {
            outputs: thinking
                .is_some_and(|thinking| thinking)
                .then(|| reasoning("", true))
                .into_iter()
                .collect(),
            ..Told::default()
        }
    }

    fn item(&mut self, method: &str, params: &Map<String, Value>) -> Result<Told, Wrong> {
        let Some(item) = params.get("item").and_then(Value::as_object) else {
            return Ok(Told::default());
        };
        match text(item, "type") {
            "reasoning" if method == "item/completed" => Ok(self.paused(params)),
            "userMessage" | "agentMessage" | "reasoning" | "plan" | "hookPrompt" => Ok(Told::default()),
            "contextCompaction" => {
                self.forgot = true;
                Ok(Told::default())
            }
            "mcpToolCall" => self.tool(item),
            other => {
                let why = format!("used something other than WordPerch's tools: {}", form(&[other]));
                Err((Problem::NotAllowed, why.into()))
            }
        }
    }

    fn tool(&mut self, item: &Map<String, Value>) -> Result<Told, Wrong> {
        let foreign = (Problem::NotAllowed, "used a tool that isn't WordPerch's".into());
        let ours = text(item, "server") == self.tools.server;
        let name = self.tools.known(text(item, "tool")).filter(|_| ours).ok_or(foreign)?;
        let call = text(item, "id");
        let known = self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.calls.iter().any(|one| one == call));
        if known {
            return Ok(Told::default());
        }
        let used = Output::UsedTool(name.to_owned());
        if let Some(turn) = &mut self.turn {
            turn.calls.push(call.to_owned());
        }
        Ok(Told {
            outputs: vec![used],
            ..Told::default()
        })
    }
}

fn reasoning(text: &str, last: bool) -> Output {
    Output::Reasoning(Piece {
        text: text.to_owned(),
        last,
    })
}

pub(crate) fn work(id: &str, state: WorkState) -> Output {
    Output::Work(AgentWork {
        id: id.to_owned(),
        state,
    })
}

#[cfg(test)]
mod tests;
