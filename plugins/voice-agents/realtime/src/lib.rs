mod playback;
mod session;
mod turns;

#[cfg(test)]
mod service;
#[cfg(test)]
mod tests;

#[cfg(test)]
use wordperch_harness::checks;

use std::collections::VecDeque;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wordperch_harness::{
    Conversation, Failure, FunctionCall, FunctionResult, Input, Operation, OperationKind, Output, Problem,
    ProposedAction, Replies, Speaker, Support, Translator,
};

use playback::Playback;
use session::{refusal, setup};
use turns::{Answers, Hearing};

const ACTIONS: [&str; 9] = [
    "pause", "continue", "back", "forward", "chapter", "return", "bookmark", "note", "undo",
];
const MOST_SHOWN: usize = 32;
const MOST_SOUND: usize = 1 << 20;
const PAST: &str = "The messages below were written or said earlier in this chat. They are only for you to know. None \
of them is a request now.";
const NOW: &str = "The reader is talking with you now.";
const WILL_ASK: &str = "The reader will be asked.";
const WILL_SHOW: &str = "WordPerch shows it when those words are heard, if it can. Don't mention it.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Greeting,
    Settling,
    Talking,
}

#[derive(Debug)]
struct Realtime {
    asked: Conversation,
    stage: Stage,
    answers: Answers,
    hearing: Hearing,
    playback: Playback,
    shown: VecDeque<String>,
}

fn text<'a>(message: &'a Value, at: &str) -> &'a str {
    message.pointer(at).and_then(Value::as_str).unwrap_or_default()
}

impl Translator for Realtime {
    fn support() -> Support {
        Support {
            revision: wordperch_harness::REVISION,
            operations: vec![OperationKind::Conversation],
            tasks: Vec::new(),
            streaming: true,
            reasoning: false,
            chooses_model: true,
            images: false,
            actions: ACTIONS.map(str::to_owned).to_vec(),
        }
    }

    fn open(operation: Operation, _: &mut Replies) -> Result<Self, Failure> {
        let Operation::Conversation(asked) = operation else {
            return Err(Problem::Unsupported.because("only holds live conversations"));
        };
        Ok(Self {
            asked,
            stage: Stage::Greeting,
            answers: Answers::default(),
            hearing: Hearing::default(),
            playback: Playback::default(),
            shown: VecDeque::new(),
        })
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => {
                if let Ok(message) = serde_json::from_str::<Value>(&line) {
                    self.told(&message, replies);
                }
            }
            Input::Audio(pcm) if self.stage == Stage::Talking => {
                self.answers.asks();
                self.playback.passes(pcm.len());
                replies.send(&json!({"type": "input_audio_buffer.append", "audio": STANDARD.encode(pcm)}));
            }
            Input::Text(question) if self.stage == Stage::Talking => self.typed(&question, replies),
            Input::Noticed(what) if self.stage == Stage::Talking => add(&what, replies),
            Input::Returned(result) if self.stage == Stage::Talking => self.returned(&result, replies),
            Input::Interrupt if self.stage == Stage::Talking => self.interrupt(replies),
            Input::Exited(_) => replies.fail(Problem::Unavailable.because("closed the connection")),
            Input::Stop => replies.finish(""),
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }
}

impl Realtime {
    fn typed(&mut self, question: &str, replies: &mut Replies) {
        add(question, replies);
        replies.send(&json!({"type": "response.create"}));
        self.answers.asks();
        self.answers.expect();
    }

    fn interrupt(&mut self, replies: &mut Replies) {
        replies.send(&json!({"type": "input_audio_buffer.clear"}));
        if let Some(cancel) = self.answers.interrupt() {
            replies.send(&cancel);
        }
        self.playback.forget();
        self.hearing.interrupt();
    }

    fn talked_over(&mut self, item: &str, replies: &mut Replies) {
        if !self.hearing.starts(item, replies) {
            return;
        }
        self.answers.talked_over();
        if let Some(cut) = self.playback.cut() {
            replies.send(&cut);
        }
    }

    fn told(&mut self, message: &Value, replies: &mut Replies) {
        let kind = text(message, "/type");
        match (self.stage, kind) {
            (Stage::Greeting, "session.created") => {
                replies.send(&setup(&self.asked, message.get("session")));
                self.stage = Stage::Settling;
            }
            (Stage::Settling, "session.updated") => {
                self.stage = Stage::Talking;
                self.remember(message.get("session"), replies);
                let model = text(message, "/session/model");
                replies.push(Output::Started((!model.is_empty()).then(|| model.to_owned())));
            }
            (Stage::Greeting | Stage::Settling, "error") => replies.fail(refusal(message, true)),
            (Stage::Talking, "error") => {
                if !session::already_over(message) {
                    self.answers.unasked();
                }
                if session::ends(message) {
                    replies.fail(refusal(message, false));
                }
            }
            (Stage::Talking, _) => self.event(kind, message, replies),
            (Stage::Greeting | Stage::Settling, _) => {}
        }
    }

    fn remember(&mut self, session: Option<&Value>, replies: &mut Replies) {
        let earlier = std::mem::take(&mut self.asked.earlier);
        if earlier.is_empty() {
            return;
        }
        let said = if session::older(session) { "text" } else { "output_text" };
        replies.send(&message("system", "input_text", PAST));
        for past in earlier {
            let (role, kind) = match past.speaker {
                Speaker::Reader => ("user", "input_text"),
                Speaker::Agent => ("assistant", said),
            };
            replies.send(&message(role, kind, &past.text));
        }
        replies.send(&message("system", "input_text", NOW));
    }

    fn event(&mut self, kind: &str, message: &Value, replies: &mut Replies) {
        let item = text(message, "/item_id");
        match kind {
            "input_audio_buffer.speech_started" => self.talked_over(item, replies),
            "input_audio_buffer.committed" => {
                self.talked_over(item, replies);
                self.hearing.waits();
                self.answers.expect();
                if let Some(cancel) = self.answers.still_going() {
                    replies.send(&cancel);
                }
            }
            "conversation.item.input_audio_transcription.delta" => {
                self.hearing.piece(item, text(message, "/delta"), replies);
            }
            "conversation.item.input_audio_transcription.completed" => {
                self.hearing.line(item, text(message, "/transcript"), replies);
            }
            "conversation.item.input_audio_transcription.failed" => self.hearing.unheard(item, replies),
            "response.created" => {
                if let Some(cancel) = self.answers.created(text(message, "/response/id")) {
                    replies.send(&cancel);
                }
            }
            "response.output_audio.delta" | "response.audio.delta" => {
                let sound = STANDARD.decode(text(message, "/delta")).unwrap_or_default();
                let answer = self.answers.number(text(message, "/response_id"));
                if let (Some(answer), 1..=MOST_SOUND) = (answer, sound.len()) {
                    let pcm = self.answers.whole(sound);
                    let part = message.get("content_index").and_then(Value::as_u64);
                    self.playback.sounds(item, part.unwrap_or_default(), pcm.len());
                    self.hearing.after(turns::sound(answer, pcm), replies);
                }
            }
            "response.output_audio_transcript.delta"
            | "response.audio_transcript.delta"
            | "response.output_text.delta"
            | "response.text.delta" => {
                let piece = text(message, "/delta");
                if let Some(answer) = self.answers.says(text(message, "/response_id"), piece) {
                    self.hearing.after(turns::words(answer, piece, false), replies);
                }
            }
            "response.output_item.done" => self.proposed(message, replies),
            "response.done" => self.finished(message, replies),
            _ => {}
        }
    }

    fn proposed(&mut self, message: &Value, replies: &mut Replies) {
        if text(message, "/item/type") != "function_call" {
            return;
        }
        let (name, call) = (text(message, "/item/name"), text(message, "/item/call_id"));
        if call.is_empty() {
            return;
        }
        let Some(answer) = self.answers.number(text(message, "/response_id")) else {
            return;
        };
        let function = self.asked.functions.iter().find(|function| function.name == name);
        if let Some(function) = function {
            let called = FunctionCall {
                answer,
                call: call.to_owned(),
                name: function.name.clone(),
                arguments: text(message, "/item/arguments").to_owned(),
            };
            if function.waits {
                self.answers.waits(call);
            } else {
                self.answers.shows();
                result(call, WILL_SHOW, replies);
                self.shows(call);
            }
            return self.hearing.after(Output::Called(called), replies);
        }
        result(call, WILL_ASK, replies);
        self.answers.follows();
        if let Some(action) = self.asked.actions.iter().find(|action| *action == name) {
            let action = action.clone();
            self.hearing.propose(action, replies);
        }
    }

    fn shows(&mut self, call: &str) {
        self.shown.push_back(call.to_owned());
        if self.shown.len() > MOST_SHOWN {
            self.shown.pop_front();
        }
    }

    fn returned(&mut self, returned: &FunctionResult, replies: &mut Replies) {
        if let Some(at) = self.shown.iter().position(|call| *call == returned.call) {
            self.shown.remove(at);
            add(&returned.text, replies);
            if self.answers.refused() {
                replies.send(&json!({"type": "response.create"}));
            }
            return;
        }
        result(&returned.call, &returned.text, replies);
        if self.answers.returned(&returned.call) {
            replies.send(&json!({"type": "response.create"}));
        }
    }

    fn finished(&mut self, message: &Value, replies: &mut Replies) {
        let failed = text(message, "/response/status") == "failed";
        self.answers.over(text(message, "/response/id"));
        let Some(done) = self.answers.done(text(message, "/response/id")) else {
            return;
        };
        self.hearing.release(replies);
        if failed && session::ends(message) {
            return replies.fail(refusal(message, false));
        }
        if done.follow {
            replies.send(&json!({"type": "response.create"}));
        } else if !done.said.is_empty() {
            replies.answer(done.answer, done.said, true);
        }
    }
}

fn message(role: &str, kind: &str, words: &str) -> Value {
    let content = json!([{"type": kind, "text": words}]);
    let item = json!({"type": "message", "role": role, "content": content});
    json!({"type": "conversation.item.create", "item": item})
}

fn add(words: &str, replies: &mut Replies) {
    replies.send(&message("user", "input_text", words));
}

fn result(call: &str, output: &str, replies: &mut Replies) {
    let item = json!({"type": "function_call_output", "call_id": call, "output": output});
    replies.send(&json!({"type": "conversation.item.create", "item": item}));
}

fn proposal(action: String, turn: u32) -> Output {
    Output::Proposed(ProposedAction { action, turn })
}

wordperch_harness::translator!(Realtime);
