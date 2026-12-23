use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde_json::{Map, Value, json};

use wordperch_harness::{AnswerAudio, AnswerPiece, Conversation, HeardPiece, Outcome, Output, Problem, WorkState};

use crate::backing::{Backing, work};
use crate::refusal;

const PREFIX: &str = "thread/realtime/";
const NO_TOOLS: &str = "No tools. No file access. Talk only about the passage the reader chose.";
const RATE: i64 = 24_000;
const MAX_CHUNK: usize = 24_000;
const MAX_TEXT: usize = 2_000;
const MAX_AUDIO: usize = 1 << 20;

const LENIENT: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waiting {
    Initialize,
    Account,
    Thread,
    Start,
    Notice,
    Aside,
    Stop,
}

#[derive(Debug, Default)]
struct Opening {
    accepted: bool,
    announced: bool,
    answer: Option<String>,
    done: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Words {
    #[default]
    Coming,
    Said,
    Stopped,
}

#[derive(Debug, Default)]
struct Answers {
    current: u32,
    item: Option<String>,
    stale: Option<String>,
    asked: bool,
    muted: bool,
    words: Words,
}

impl Answers {
    fn begins(&self) -> bool {
        self.asked || (self.current == 0 && !self.muted)
    }

    fn begin(&mut self, item: Option<String>) {
        self.current += 1;
        self.stale = self.item.take();
        self.item = item;
        self.asked = false;
        self.muted = false;
        self.words = Words::Coming;
    }

    fn unnamed(&mut self) -> Option<u32> {
        if self.words == Words::Stopped {
            return None;
        }
        if self.begins() {
            self.begin(None);
        }
        (!self.muted).then_some(self.current)
    }

    fn named(&mut self, item: String) -> Option<u32> {
        if self.stale.as_ref() == Some(&item) {
            return None;
        }
        if self.item.as_ref() != Some(&item) {
            if self.begins() {
                self.begin(Some(item));
            } else if let Some(before) = self.item.replace(item) {
                self.stale = Some(before);
            }
        }
        (!self.muted).then_some(self.current)
    }

    fn ends(&mut self) {
        self.words = Words::Said;
    }

    const fn interrupt(&mut self) {
        if self.current > 0 && !self.muted && matches!(self.words, Words::Coming) {
            self.words = Words::Stopped;
        }
        self.muted = true;
        self.asked = false;
    }

    const fn speaks(&mut self) {
        self.asked |= self.muted;
    }
}

#[derive(Debug, Default)]
struct Turns {
    current: u32,
    speaking: bool,
    asked: bool,
}

impl Turns {
    fn heard(&mut self, text: &str, last: bool) -> (u32, bool) {
        if !self.speaking {
            self.current += 1;
            self.asked = false;
        }
        let asks = !self.asked && !text.trim().is_empty();
        self.asked |= asks;
        self.speaking = !last;
        (self.current, asks)
    }
}

#[derive(Debug)]
pub(crate) struct Voice {
    asked: Conversation,
    backing: Backing,
    ids: i64,
    pending: BTreeMap<i64, Waiting>,
    thread: Option<String>,
    opening: Opening,
    answers: Answers,
    turns: Turns,
    stopping: bool,
    ended: bool,
}

impl Voice {
    pub(crate) fn open(asked: Conversation) -> (Self, Vec<Output>) {
        let mut translator = Self {
            backing: Backing::new(&asked),
            asked,
            ids: 0,
            pending: BTreeMap::new(),
            thread: None,
            opening: Opening::default(),
            answers: Answers::default(),
            turns: Turns::default(),
            stopping: false,
            ended: false,
        };
        let info = json!({"clientInfo": {"name": "wordperch", "title": "WordPerch", "version": "2"},
            "capabilities": {"experimentalApi": true}});
        let first = translator.call(Waiting::Initialize, "initialize", &info);
        (translator, vec![first])
    }

    pub(crate) fn line(&mut self, line: &str) -> Vec<Output> {
        if self.ended {
            return Vec::new();
        }
        let Ok(Value::Object(mut packet)) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let id = primitive(packet.get("id")).and_then(|id| id.parse::<i64>().ok());
        let method = primitive(packet.get("method"));
        match (id, method) {
            (Some(id), None) => self.answered(id, &packet),
            (None, Some(method)) => match packet.get_mut("params") {
                Some(Value::Object(params)) => self.notified(&method, params),
                _ => Vec::new(),
            },
            (Some(id), Some(_)) => vec![declined(id)],
            _ => Vec::new(),
        }
    }

    pub(crate) fn audio(&mut self, pcm: &[u8]) -> Vec<Output> {
        if self.ended || !(2..=MAX_CHUNK).contains(&pcm.len()) || !pcm.len().is_multiple_of(2) {
            return Vec::new();
        }
        let Some(thread) = &self.thread else { return Vec::new() };
        let params = json!({"threadId": thread, "audio": {"data": STANDARD.encode(pcm), "sampleRate": RATE,
            "numChannels": 1, "samplesPerChannel": pcm.len() / 2, "itemId": null}});
        self.answers.speaks();
        vec![self.call(Waiting::Notice, "thread/realtime/appendAudio", &params)]
    }

    pub(crate) fn text(&mut self, question: &str) -> Vec<Output> {
        if self.ended {
            return Vec::new();
        }
        let Some(thread) = &self.thread else { return Vec::new() };
        let params = json!({"threadId": thread, "text": take(question, MAX_TEXT), "role": "user"});
        self.answers.asked = true;
        let over = self.backing.asked();
        let mut out = self.end_turn(over);
        out.push(self.call(Waiting::Notice, "thread/realtime/appendText", &params));
        out
    }

    pub(crate) fn noticed(&mut self, what: &str) -> Vec<Output> {
        if self.ended || !self.backing.works() {
            return Vec::new();
        }
        let Some(thread) = &self.thread else { return Vec::new() };
        let params = json!({"threadId": thread, "items": Backing::did(take(what, MAX_TEXT))});
        vec![self.call(Waiting::Aside, "thread/inject_items", &params)]
    }

    pub(crate) fn interrupt(&mut self) -> Vec<Output> {
        self.answers.interrupt();
        let over = self.backing.stop();
        self.end_turn(over)
    }

    pub(crate) fn stop(&mut self) -> Vec<Output> {
        if self.ended || self.stopping {
            return Vec::new();
        }
        self.stopping = true;
        let Some(thread) = &self.thread else {
            return self.end(Output::Ended(Outcome::Finished(String::new())));
        };
        let params = json!({"threadId": thread});
        vec![self.call(Waiting::Stop, "thread/realtime/stop", &params)]
    }

    pub(crate) fn exited(&mut self) -> Vec<Output> {
        self.closed("stopped")
    }

    fn call(&mut self, waiting: Waiting, method: &str, params: &Value) -> Output {
        self.ids += 1;
        self.pending.insert(self.ids, waiting);
        let mut line = json!({"id": self.ids, "method": method, "params": params}).to_string();
        line.push('\n');
        Output::Write(line)
    }

    fn answered(&mut self, id: i64, packet: &Map<String, Value>) -> Vec<Output> {
        let Some(waiting) = self.pending.remove(&id) else {
            return Vec::new();
        };
        if waiting == Waiting::Stop {
            return self.end(Output::Ended(Outcome::Finished(String::new())));
        }
        if waiting == Waiting::Aside {
            return Vec::new();
        }
        if let Some(error) = packet.get("error").and_then(Value::as_object) {
            let message = primitive(error.get("message")).unwrap_or_default();
            return self.failed(refusal::classify(&message));
        }
        let result = packet.get("result").and_then(Value::as_object);
        match waiting {
            Waiting::Initialize => {
                let mut initialized = json!({"method": "initialized"}).to_string();
                initialized.push('\n');
                let account = self.call(Waiting::Account, "account/read", &json!({"refreshToken": false}));
                vec![Output::Write(initialized), account]
            }
            Waiting::Account => self.account(result),
            Waiting::Thread => self.thread(result),
            Waiting::Start => {
                self.opening.accepted = true;
                self.opened()
            }
            Waiting::Notice | Waiting::Aside | Waiting::Stop => Vec::new(),
        }
    }

    fn account(&mut self, result: Option<&Map<String, Value>>) -> Vec<Output> {
        let account = result.and_then(|r| r.get("account")).and_then(Value::as_object);
        match account.map(|a| primitive(a.get("type"))) {
            None => self.failed((Problem::SignedOut, "has no sign-in")),
            Some(Some(kind)) if kind == "chatgpt" => {
                let instructions = if self.backing.works() {
                    self.asked.work.as_str()
                } else {
                    NO_TOOLS
                };
                let mut params = json!({"ephemeral": true, "cwd": "/work", "approvalPolicy": "never",
                    "sandbox": "read-only", "allowProviderModelFallback": false, "dynamicTools": [],
                    "useSearchMcp": false, "baseInstructions": instructions});
                if let (Some(model), Some(fields)) = (&self.asked.model, params.as_object_mut()) {
                    fields.insert("model".to_owned(), model.as_str().into());
                }
                vec![self.call(Waiting::Thread, "thread/start", &params)]
            }
            Some(_) => self.failed((Problem::Account, "isn't signed in with ChatGPT")),
        }
    }

    fn thread(&mut self, result: Option<&Map<String, Value>>) -> Vec<Output> {
        let id = result
            .and_then(|r| r.get("thread"))
            .and_then(Value::as_object)
            .and_then(|t| primitive(t.get("id")))
            .filter(|id| (1..=128).contains(&id.encode_utf16().count()));
        let Some(id) = id else {
            return self.failed((Problem::Failed, "opened no conversation"));
        };
        let transport = match &self.asked.offer {
            Some(sdp) => json!({"type": "webrtc", "sdp": sdp}),
            None => json!({"type": "websocket"}),
        };
        let mut params = json!({"threadId": id, "version": "v3", "outputModality": "audio",
            "includeStartupContext": false, "flushTranscriptTailOnSessionEnd": false,
            "backendReasoningStatus": false, "prompt": self.asked.instructions,
            "initialItems": [{"role": "developer", "text": self.asked.context}], "transport": transport});
        if let (Some(params), Value::Object(hands_off)) = (params.as_object_mut(), self.backing.hand_off()) {
            params.extend(hands_off);
        }
        self.thread = Some(id);
        let earlier = self.remind();
        let start = self.call(Waiting::Start, "thread/realtime/start", &params);
        earlier.into_iter().chain([start]).collect()
    }

    fn remind(&mut self) -> Option<Output> {
        let items = self.backing.earlier()?;
        let params = json!({"threadId": self.thread.as_deref()?, "items": items});
        Some(self.call(Waiting::Aside, "thread/inject_items", &params))
    }

    fn end_turn(&mut self, turn: Option<String>) -> Vec<Output> {
        let Some(turn) = turn else { return Vec::new() };
        let mut out = vec![work(&turn, WorkState::Stopped)];
        out.extend(self.drop_turn(&turn));
        out
    }

    fn drop_turn(&mut self, turn: &str) -> Option<Output> {
        let params = json!({"threadId": self.thread.as_deref()?, "turnId": turn});
        Some(self.call(Waiting::Aside, "turn/interrupt", &params))
    }

    fn opened(&mut self) -> Vec<Output> {
        let ready = if self.asked.offer.is_some() {
            self.opening.accepted && self.opening.answer.is_some()
        } else {
            self.opening.accepted && self.opening.announced
        };
        if self.opening.done || !ready {
            return Vec::new();
        }
        self.opening.done = true;
        vec![Output::Started(self.opening.answer.take())]
    }

    fn sdp(&mut self, params: &Map<String, Value>) -> Vec<Output> {
        let Some(sdp) = primitive(params.get("sdp")) else {
            return Vec::new();
        };
        if sdp.len() >= 65_536 || !sdp.contains("m=audio ") || sdp.contains("m=video ") {
            return self.failed((Problem::Failed, "returned an unexpected voice session"));
        }
        self.opening.answer = Some(sdp);
        self.opened()
    }

    fn notified(&mut self, method: &str, params: &mut Map<String, Value>) -> Vec<Output> {
        if let Some(thread) = primitive(params.get("threadId"))
            && self.thread.as_deref() != Some(thread.as_str())
        {
            return Vec::new();
        }
        if method.starts_with("turn/") || method.starts_with("item/") || method.starts_with("thread/tokenUsage/") {
            return self.worked(method, params);
        }
        match method.strip_prefix(PREFIX) {
            Some("started") => {
                self.opening.announced = true;
                self.opened()
            }
            Some("sdp") => self.sdp(params),
            Some("transcript/delta") => self.transcript(params, "delta", false),
            Some("transcript/done") => self.transcript(params, "text", true),
            Some("outputAudio/delta") => self.sound(params).into_iter().collect(),
            Some("error") => {
                let message = primitive(params.get("message")).unwrap_or_default();
                self.failed(refusal::classify(&message))
            }
            Some("closed") => self.closed("closed the voice"),
            _ => Vec::new(),
        }
    }

    fn worked(&mut self, method: &str, params: &Map<String, Value>) -> Vec<Output> {
        let told = match self.backing.told(method, params) {
            Ok(told) => told,
            Err(wrong) => return self.failed(wrong),
        };
        let mut out = told.outputs;
        out.extend(told.unwanted.and_then(|turn| self.drop_turn(&turn)));
        if told.forgot {
            out.extend(self.remind());
        }
        out
    }

    fn transcript(&mut self, params: &Map<String, Value>, key: &str, last: bool) -> Vec<Output> {
        let Some(text) = primitive(params.get(key)) else {
            return Vec::new();
        };
        match primitive(params.get("role")).as_deref() {
            Some("user") => {
                let (turn, asks) = self.turns.heard(&text, last);
                let over = if asks { self.backing.asked() } else { None };
                self.answers.asked |= last;
                let mut out = self.end_turn(over);
                out.push(Output::Heard(HeardPiece { turn, text, last }));
                out
            }
            Some("assistant") => {
                let answer = self.answers.unnamed();
                if last {
                    self.answers.ends();
                }
                answer
                    .map(|answer| Output::Answer(AnswerPiece { answer, text, last }))
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn sound(&mut self, params: &mut Map<String, Value>) -> Option<Output> {
        let audio = params.get_mut("audio")?.as_object_mut()?;
        let int = |name: &str| primitive(audio.get(name)).and_then(|v| v.parse::<i64>().ok());
        if int("sampleRate") != Some(RATE) || int("numChannels") != Some(1) {
            return None;
        }
        let answer = match primitive(audio.get("itemId")) {
            Some(item) => self.answers.named(item),
            None => self.answers.unnamed(),
        }?;
        let pcm = LENIENT.decode(audio.get("data")?.as_str()?).ok()?;
        (!pcm.is_empty() && pcm.len() <= MAX_AUDIO).then_some(Output::Audio(AnswerAudio { answer, pcm }))
    }

    fn closed(&mut self, reason: &'static str) -> Vec<Output> {
        if self.stopping {
            self.end(Output::Ended(Outcome::Finished(String::new())))
        } else {
            self.failed((Problem::Unavailable, reason))
        }
    }

    fn failed(&mut self, (problem, detail): (Problem, impl Into<String>)) -> Vec<Output> {
        self.end(Output::Ended(Outcome::Failed(problem.because(detail))))
    }

    fn end(&mut self, reply: Output) -> Vec<Output> {
        if self.ended {
            return Vec::new();
        }
        self.ended = true;
        self.pending.clear();
        vec![reply]
    }
}

fn declined(id: i64) -> Output {
    let error = json!({"code": -32601, "message": "WordPerch doesn't do this."});
    Output::Write(format!("{}\n", json!({"id": id, "error": error})))
}

fn primitive(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

fn take(text: &str, units: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find_map(|(at, c)| {
        used += c.len_utf16();
        (used > units).then_some(at)
    });
    end.and_then(|end| text.get(..end)).unwrap_or(text)
}

#[cfg(test)]
mod tests;
