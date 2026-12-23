use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::checks::{Caught, Listener, Service, reply};

#[derive(Debug, Default)]
pub(crate) struct TalkServer {
    passage: String,
    listener: Listener,
    turn: u32,
    answers: u16,
}

impl TalkServer {
    fn answer(&mut self, line: &str) -> Vec<Value> {
        self.answers += 1;
        let answer = self.answers;
        let reply = reply(&self.passage, line, answer, &[]);
        let words = |text: &str, last: bool| json!({"is": "words", "answer": answer, "text": text, "last": last});
        let work = |last: bool| json!({"is": "work", "answer": answer, "last": last});
        let thought = |text: &str, last: bool| json!({"is": "thought", "answer": answer, "text": text, "last": last});
        let mut out = vec![
            work(false),
            thought("Looking for where it says ", false),
            thought("who has it.", true),
            work(true),
        ];
        out.extend(reply.pieces.iter().map(|piece| words(piece, false)));
        for sound in reply.sound {
            out.push(json!({"is": "sound", "answer": answer, "data": STANDARD.encode(sound)}));
        }
        out.push(words(&reply.text, true));
        out
    }

    fn listen(&mut self, sound: &str) -> Vec<Value> {
        let mut out = Vec::new();
        for caught in self.listener.hear(&STANDARD.decode(sound).unwrap_or_default()) {
            let turn = self.turn + 1;
            let heard = |text: &str, last: bool| json!({"is": "heard", "turn": turn, "text": text, "last": last});
            match caught {
                Caught::Piece(text) => out.push(heard(&text, false)),
                Caught::Line(text) => {
                    self.turn = turn;
                    out.push(heard(&text, true));
                    out.extend(self.answer(&text));
                }
            }
        }
        out
    }
}

impl Service for TalkServer {
    fn hears(&mut self, message: &Value) -> Vec<Value> {
        if let Some(passage) = message.pointer("/hello/passage").and_then(Value::as_str) {
            passage.clone_into(&mut self.passage);
            return vec![json!({"is": "ready"})];
        }
        if let Some(sound) = message.get("sound").and_then(Value::as_str) {
            return self.listen(sound);
        }
        let asked = message.get("ask").and_then(Value::as_str);
        asked.map_or_else(Vec::new, |line| self.answer(line))
    }
}
