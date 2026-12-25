use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::checks::{Caught, ENDLESS, Listener, Service, reply};

const OVERLAP: usize = 3;

#[derive(Debug, Default)]
pub(crate) struct Voices {
    context: String,
    offered: Vec<String>,
    listener: Listener,
    typed: String,
    turns: u32,
    answers: u16,
    going: Option<Value>,
}

pub(crate) fn greeting() -> Value {
    json!({"type": "session.created", "session": {"type": "realtime", "model": "stand-in", "audio": {}}})
}

impl Voices {
    fn answer(&mut self, line: &str) -> Vec<Value> {
        self.answers += 1;
        let id = format!("resp-{}", self.answers);
        let about = |kind: &str, field: &str, value: Value| {
            let mut event = json!({"type": kind, "response_id": id});
            if let Some(event) = event.as_object_mut() {
                event.insert(field.to_owned(), value);
            }
            event
        };
        let reply = reply(&self.context, line, self.answers, &self.offered);
        let mut out = vec![json!({"type": "response.created", "response": {"id": id, "status": "in_progress"}})];
        for piece in reply.pieces {
            out.push(about("response.output_audio_transcript.delta", "delta", piece.into()));
        }
        for sound in reply.sound {
            let mut delta = about("response.output_audio.delta", "delta", STANDARD.encode(sound).into());
            if let Some(delta) = delta.as_object_mut() {
                delta.insert("item_id".to_owned(), format!("said-{}", self.answers).into());
                delta.insert("content_index".to_owned(), 0.into());
            }
            out.push(delta);
        }
        if line == ENDLESS {
            self.going = out.last().cloned();
            return out;
        }
        if let Some(action) = reply.action {
            let item = json!({"type": "function_call", "name": action, "call_id": "call-1", "arguments": "{}"});
            out.push(about("response.output_item.done", "item", item));
        }
        out.push(json!({"type": "response.done", "response": {"id": id, "status": "completed"}}));
        out
    }

    fn starts(&mut self, item: &str) -> Vec<Value> {
        let mut out = vec![json!({"type": "input_audio_buffer.speech_started", "item_id": item})];
        if let Some(late) = self.going.take() {
            let id = late.get("response_id").cloned().unwrap_or_default();
            out.extend(std::iter::repeat_n(late, OVERLAP));
            out.push(json!({"type": "response.done", "response": {"id": id, "status": "cancelled"}}));
        }
        out
    }

    fn listen(&mut self, sound: &str) -> Vec<Value> {
        const HEARD: &str = "conversation.item.input_audio_transcription";
        let mut out = Vec::new();
        for caught in self.listener.hear(&STANDARD.decode(sound).unwrap_or_default()) {
            let item = format!("item-{}", self.turns);
            match caught {
                Caught::Piece(text) => {
                    out.extend(self.starts(&item));
                    let words = !text.trim().is_empty();
                    out.extend(
                        words.then(|| json!({"type": format!("{HEARD}.delta"), "item_id": item, "delta": text})),
                    );
                }
                Caught::Line(text) if text.trim().is_empty() => {
                    self.turns += 1;
                    out.push(json!({"type": "input_audio_buffer.committed", "item_id": item}));
                    out.push(json!({"type": format!("{HEARD}.completed"), "item_id": item, "transcript": ""}));
                }
                Caught::Line(text) => {
                    self.turns += 1;
                    out.push(json!({"type": "input_audio_buffer.committed", "item_id": item}));
                    let mut answer = self.answer(&text);
                    let late = answer.split_off(2);
                    out.extend(answer);
                    out.push(json!({"type": format!("{HEARD}.completed"), "item_id": item, "transcript": text}));
                    out.extend(late);
                }
            }
        }
        out
    }
}

impl Service for Voices {
    fn hears(&mut self, message: &Value) -> Vec<Value> {
        let text = |at: &str| {
            message
                .pointer(at)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        match text("/type").as_str() {
            "session.update" => {
                self.context = text("/session/instructions");
                let tools = message.pointer("/session/tools").and_then(Value::as_array);
                self.offered = tools
                    .into_iter()
                    .flatten()
                    .filter_map(|tool| tool.get("name")?.as_str().map(str::to_owned))
                    .collect();
                vec![json!({"type": "session.updated", "session": {"model": "stand-in"}})]
            }
            "input_audio_buffer.append" => self.listen(&text("/audio")),
            "input_audio_buffer.clear" => {
                self.listener = Listener::default();
                vec![json!({"type": "input_audio_buffer.cleared"})]
            }
            "conversation.item.create" => {
                self.typed = text("/item/content/0/text");
                Vec::new()
            }
            "response.create" => {
                let typed = std::mem::take(&mut self.typed);
                self.answer(&typed)
            }
            _ => Vec::new(),
        }
    }
}
