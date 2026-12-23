use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::checks::{Caught, Listener, Service, reply};

const THREAD: &str = "stand-in";

#[derive(Debug, Default)]
pub(crate) struct AppServer {
    context: String,
    listener: Listener,
    answers: u16,
    hands_off: bool,
}

fn event(method: &str, mut params: Value) -> Value {
    if let Some(params) = params.as_object_mut() {
        params.insert("threadId".to_owned(), THREAD.into());
    }
    json!({"method": method, "params": params})
}

fn note(name: &str, params: Value) -> Value {
    event(&format!("thread/realtime/{name}"), params)
}

fn worked_out(turn: &str) -> [Value; 6] {
    let state = |status: &str| json!({"turn": {"id": turn, "status": status}});
    let thought = |delta: &str| json!({"turnId": turn, "itemId": "thought", "summaryIndex": 0, "delta": delta});
    let item = json!({"type": "reasoning", "id": "thought"});
    [
        event("turn/started", state("inProgress")),
        event("item/reasoning/textDelta", json!({"turnId": turn, "delta": "Raw. "})),
        event("item/reasoning/summaryTextDelta", thought("Looking for where ")),
        event("item/reasoning/summaryTextDelta", thought("it says so.")),
        event("item/completed", json!({"turnId": turn, "item": item})),
        event("turn/completed", state("completed")),
    ]
}

impl AppServer {
    fn answer(&mut self, line: &str) -> Vec<Value> {
        self.answers += 1;
        let item = format!("item-{}", self.answers);
        let reply = reply(&self.context, line, self.answers, &[]);
        let mut out = Vec::new();
        if self.hands_off {
            out.extend(worked_out(&format!("turn-{}", self.answers)));
        }
        for piece in reply.pieces {
            out.push(note("transcript/delta", json!({"role": "assistant", "delta": piece})));
        }
        for sound in reply.sound {
            let audio = json!({"data": STANDARD.encode(sound), "sampleRate": 24_000, "numChannels": 1, "itemId": item});
            out.push(note("outputAudio/delta", json!({"audio": audio})));
        }
        out.push(note(
            "transcript/done",
            json!({"role": "assistant", "text": reply.text}),
        ));
        out
    }

    fn listen(&mut self, params: &Value) -> Vec<Value> {
        let data = params
            .pointer("/audio/data")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut out = Vec::new();
        for caught in self.listener.hear(&STANDARD.decode(data).unwrap_or_default()) {
            match caught {
                Caught::Piece(text) => out.push(note("transcript/delta", json!({"role": "user", "delta": text}))),
                Caught::Line(text) => {
                    out.push(note("transcript/done", json!({"role": "user", "text": text})));
                    out.extend(self.answer(&text));
                }
            }
        }
        out
    }
}

impl Service for AppServer {
    fn hears(&mut self, message: &Value) -> Vec<Value> {
        let Some(id) = message.get("id") else {
            return Vec::new();
        };
        let params = message.get("params").cloned().unwrap_or_default();
        let done = |result: Value| json!({"id": id, "result": result});
        let text = |at: &str| {
            params
                .pointer(at)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        match message.get("method").and_then(Value::as_str).unwrap_or_default() {
            "account/read" => vec![done(json!({"account": {"type": "chatgpt"}}))],
            "thread/start" => vec![done(json!({"thread": {"id": THREAD}}))],
            "thread/realtime/start" => {
                self.context = text("/initialItems/0/text");
                self.hands_off = params.get("clientManagedHandoffs") == Some(&Value::Bool(false));
                vec![done(json!({})), note("started", json!({}))]
            }
            "thread/realtime/appendText" => {
                let mut out = vec![done(json!({}))];
                out.extend(self.answer(&text("/text")));
                out
            }
            "thread/realtime/appendAudio" => {
                let mut out = vec![done(json!({}))];
                out.extend(self.listen(&params));
                out
            }
            "thread/realtime/stop" => vec![done(json!({})), note("closed", json!({"reason": null}))],
            _ => vec![done(json!({}))],
        }
    }
}
