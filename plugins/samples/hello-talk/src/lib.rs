#[cfg(test)]
mod service;
#[cfg(test)]
mod tests;

#[cfg(test)]
use wordperch_harness::checks;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wordperch_harness::{
    AnswerAudio, AnswerPiece, Failure, HeardPiece, Input, Operation, OperationKind, Output, Problem, Replies, Support,
    Translator, WorkState,
};

const VOICE: &str = "alto";

#[derive(Debug, Default)]
struct HelloTalk {
    ready: bool,
    newest: u32,
    stopped: u32,
}

fn number(message: &Value, field: &str) -> u32 {
    let number = message.get(field).and_then(Value::as_u64).unwrap_or_default();
    u32::try_from(number).unwrap_or_default()
}

fn words(message: &Value) -> String {
    message
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl Translator for HelloTalk {
    fn support() -> Support {
        Support {
            revision: wordperch_harness::REVISION,
            operations: vec![OperationKind::Conversation],
            tasks: Vec::new(),
            streaming: true,
            reasoning: true,
            chooses_model: false,
            images: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        let Operation::Conversation(asked) = operation else {
            return Err(Problem::Unsupported.because("only holds live conversations"));
        };
        let voice = asked.voice.as_deref().unwrap_or(VOICE);
        replies.send(&json!({"hello": {
            "instructions": asked.instructions, "passage": asked.context, "voice": voice}}));
        Ok(Self::default())
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => {
                if let Ok(message) = serde_json::from_str::<Value>(&line) {
                    self.told(&message, replies);
                }
            }
            Input::Audio(pcm) if self.ready => replies.send(&json!({"sound": STANDARD.encode(pcm)})),
            Input::Text(question) if self.ready => replies.send(&json!({"ask": question})),
            Input::Interrupt if self.newest > self.stopped => {
                self.stopped = self.newest;
                replies.send(&json!({"hush": self.newest}));
            }
            Input::Stop => {
                replies.send(&json!({"bye": true}));
                replies.finish("");
            }
            Input::Exited(_) => replies.fail(Problem::Unavailable.because("closed the connection")),
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }
}

impl HelloTalk {
    fn told(&mut self, message: &Value, replies: &mut Replies) {
        let last = message.get("last") == Some(&Value::Bool(true));
        match message.get("is").and_then(Value::as_str).unwrap_or_default() {
            "ready" if !self.ready => {
                self.ready = true;
                replies.push(Output::Started(None));
            }
            "heard" => replies.push(Output::Heard(HeardPiece {
                turn: number(message, "turn"),
                text: words(message),
                last,
            })),
            "work" => {
                let state = if last { WorkState::Finished } else { WorkState::Started };
                if let Some(answer) = self.answer(message) {
                    replies.work(answer.to_string(), state);
                }
            }
            "thought" => {
                if self.answer(message).is_some() {
                    replies.reasoning(words(message), last);
                }
            }
            "words" => {
                if let Some(answer) = self.answer(message) {
                    let text = words(message);
                    replies.push(Output::Answer(AnswerPiece { answer, text, last }));
                }
            }
            "sound" => {
                let data = message.get("data").and_then(Value::as_str).unwrap_or_default();
                if let (Some(answer), Ok(pcm)) = (self.answer(message), STANDARD.decode(data)) {
                    replies.push(Output::Audio(AnswerAudio { answer, pcm }));
                }
            }
            "sorry" => replies.fail(Problem::Failed.because("couldn't go on")),
            _ => {}
        }
    }

    fn answer(&mut self, message: &Value) -> Option<u32> {
        let answer = number(message, "answer");
        self.newest = self.newest.max(answer);
        (answer > self.stopped).then_some(answer)
    }
}

wordperch_harness::translator!(HelloTalk);
