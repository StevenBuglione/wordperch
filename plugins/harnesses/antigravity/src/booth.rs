use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wordperch_harness::checks::{Caught, Listener, PASSAGE, Service, reply};

#[derive(Debug, Default)]
pub(crate) struct Booth {
    listener: Listener,
    count: u16,
}

pub(crate) fn state(name: &str) -> Value {
    json!({"event": "state", "state": name, "version": "1.5.29", "on": false})
}

pub(crate) fn wrote(kind: &str, text: &str) -> Value {
    let line = json!({"index": 1, "type": kind, "status": "DONE", "text": text}).to_string();
    json!({"event": "transcript", "line": line, "on": false})
}

pub(crate) fn speaking(on: bool) -> Value {
    json!({"event": "speaking", "on": on})
}

pub(crate) fn sound(pcm: &[u8]) -> Value {
    json!({"event": "sound", "pcm": STANDARD.encode(pcm), "on": false})
}

impl Booth {
    fn answers(&mut self, words: &str) -> Vec<Value> {
        self.count += 1;
        let reply = reply(PASSAGE, words, self.count, &[]);
        let mut out = vec![wrote("USER_INPUT", words), speaking(true)];
        out.extend(reply.sound.iter().map(|pcm| sound(pcm)));
        out.extend([wrote("PLANNER_RESPONSE", &reply.text), speaking(false)]);
        out
    }
}

impl Service for Booth {
    fn hears(&mut self, message: &Value) -> Vec<Value> {
        match message["do"].as_str() {
            Some("press") => vec![json!({"event": "voice", "on": true, "line": "progress"})],
            Some("hush") => vec![json!({"event": "hushed", "on": false})],
            Some("sound") => {
                let pcm = STANDARD.decode(message["pcm"].as_str().unwrap()).unwrap();
                let caught = self.listener.hear(&pcm).into_iter();
                let whole = caught.filter_map(|one| match one {
                    Caught::Line(words) => Some(words),
                    Caught::Piece(_) => None,
                });
                whole
                    .collect::<Vec<_>>()
                    .iter()
                    .flat_map(|words| self.answers(words))
                    .collect()
            }
            other => panic!("the helper was sent {other:?}"),
        }
    }
}
