use std::marker::PhantomData;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::{AnswerAudio, HeardPiece, Input, Output, Problem, Replies};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spoken {
    Reader(String),
    Program(String),
}

pub trait Talker: 'static {
    const READY: &'static [&'static str];
    const SIGNED_OUT: &'static [&'static str];

    fn spoken(line: &str) -> Option<Spoken>;
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Waiting,
    Asked,
    Talking,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Floor {
    #[default]
    Open,
    Asked,
    Answering,
    Answered,
    Stopped,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Reply {
    #[default]
    Voiced,
    Awaited,
    Written,
}

#[derive(Debug)]
pub struct Call<T> {
    stage: Stage,
    floor: Floor,
    hushing: u32,
    turn: u32,
    unheard: bool,
    answer: u32,
    said: String,
    question: String,
    reply: Reply,
    speaking: bool,
    asked: bool,
    talker: PhantomData<T>,
}

impl<T> Default for Call<T> {
    fn default() -> Self {
        Self {
            stage: Stage::default(),
            floor: Floor::default(),
            hushing: 0,
            turn: 0,
            unheard: false,
            answer: 0,
            said: String::new(),
            question: String::new(),
            reply: Reply::default(),
            speaking: false,
            asked: false,
            talker: PhantomData,
        }
    }
}

fn give_up(problem: Problem, why: &str, replies: &mut Replies) {
    replies.push(Output::CloseInput);
    replies.fail(problem.because(why));
}

impl<T: Talker> Call<T> {
    pub fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => self.told(&line, replies),
            Input::Audio(pcm) if self.stage == Stage::Talking => {
                replies.send(&json!({"do": "sound", "pcm": STANDARD.encode(pcm)}));
            }
            Input::Interrupt if self.stage == Stage::Talking => {
                self.hushing += 1;
                self.floor = Floor::Stopped;
                (self.reply, self.speaking) = (Reply::Voiced, false);
                replies.send(&json!({"do": "hush"}));
            }
            Input::Audio(_) | Input::Interrupt | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) => {}
            Input::Stop => {
                replies.push(Output::CloseInput);
                replies.finish("");
            }
            Input::Exited(_) => replies.fail(Problem::Unavailable.because("closed during the conversation")),
        }
    }

    fn told(&mut self, line: &str, replies: &mut Replies) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let text = |name: &str| message.get(name).and_then(Value::as_str).unwrap_or_default();
        let on = message.get("on").and_then(Value::as_bool) == Some(true);
        match text("event") {
            "state" => self.state(text("state"), replies),
            "voice" => self.voice(on, replies),
            "answered" => {
                self.asked = true;
                replies.push(Output::Question(true));
            }
            "failed" => {
                let (problem, why) = reason(text("why"));
                match text("line") {
                    at if checked(text("why")) && !at.is_empty() => give_up(problem, &format!("{why} ({at})"), replies),
                    _ => give_up(problem, why, replies),
                }
            }
            "hushed" => self.hushing = self.hushing.saturating_sub(1),
            "speaking" if self.hushing == 0 => self.speaking(on, replies),
            "sound" if self.hushing == 0 && self.floor == Floor::Answering => {
                if let Ok(pcm) = STANDARD.decode(text("pcm")) {
                    replies.push(Output::Audio(AnswerAudio {
                        answer: self.answer,
                        pcm,
                    }));
                }
            }
            "transcript" if self.stage == Stage::Talking => match T::spoken(text("line")) {
                Some(Spoken::Reader(words)) => self.asks(&words, replies),
                Some(Spoken::Program(words)) => self.says(&words, replies),
                None => {}
            },
            _ => {}
        }
    }

    fn state(&mut self, state: &str, replies: &mut Replies) {
        if T::SIGNED_OUT.contains(&state) {
            give_up(Problem::SignedOut, "needs you to sign in again", replies);
        } else if self.stage == Stage::Waiting && T::READY.contains(&state) {
            self.stage = Stage::Asked;
            if !self.asked {
                replies.push(Output::Question(false));
            }
            replies.send(&json!({"do": "press", "key": "start"}));
        } else if self.stage == Stage::Talking && T::READY.contains(&state) && self.reply == Reply::Awaited {
            self.reply = Reply::Voiced;
            self.rests(replies);
        }
    }

    fn rests(&mut self, replies: &mut Replies) {
        if self.floor == Floor::Answering && !self.speaking && self.reply != Reply::Awaited {
            self.whole(replies);
        }
    }

    fn voice(&mut self, on: bool, replies: &mut Replies) {
        if on && self.stage == Stage::Asked {
            self.stage = Stage::Talking;
            replies.push(Output::Started(None));
        } else if !on && self.stage == Stage::Talking {
            give_up(Problem::Unavailable, "ended its voice", replies);
        }
    }

    fn heard(&self, words: &str, last: bool, replies: &mut Replies) {
        replies.push(Output::Heard(HeardPiece {
            turn: self.turn,
            text: words.to_owned(),
            last,
        }));
    }

    fn asks(&mut self, words: &str, replies: &mut Replies) {
        if self.reply == Reply::Awaited && words == self.question {
            return;
        }
        words.clone_into(&mut self.question);
        self.reply = Reply::Awaited;
        if std::mem::take(&mut self.unheard) {
            return self.heard(words, true, replies);
        }
        if self.floor == Floor::Answering {
            self.whole(replies);
        }
        self.turn += 1;
        self.floor = Floor::Asked;
        self.heard(words, true, replies);
    }

    fn begins(&mut self) {
        self.answer += 1;
        self.said.clear();
        self.floor = Floor::Answering;
    }

    fn says(&mut self, words: &str, replies: &mut Replies) {
        self.reply = Reply::Written;
        match self.floor {
            Floor::Stopped => return,
            Floor::Open | Floor::Asked => self.begins(),
            Floor::Answering | Floor::Answered => {}
        }
        let gap = if self.said.is_empty() { "" } else { " " };
        let piece = format!("{gap}{words}");
        self.said.push_str(&piece);
        if self.floor == Floor::Answered {
            self.whole(replies);
        } else {
            replies.answer(self.answer, piece, false);
        }
    }

    fn whole(&mut self, replies: &mut Replies) {
        replies.answer(self.answer, &self.said, true);
        self.floor = Floor::Answered;
    }

    fn speaking(&mut self, on: bool, replies: &mut Replies) {
        self.speaking = on;
        if !on {
            return self.rests(replies);
        }
        let goes_on = self.reply != Reply::Voiced;
        if self.reply == Reply::Written {
            self.reply = Reply::Voiced;
        }
        match self.floor {
            Floor::Answering => return,
            Floor::Answered if goes_on => {
                self.floor = Floor::Answering;
                return;
            }
            Floor::Asked => {}
            Floor::Open | Floor::Answered | Floor::Stopped => {
                self.turn += 1;
                self.unheard = true;
                self.heard("", false, replies);
            }
        }
        self.begins();
    }
}

fn checked(why: &str) -> bool {
    matches!(why, "changed_page" | "unknown_page")
}

fn reason(why: &str) -> (Problem, &'static str) {
    match why {
        "another_version" => (
            Problem::Unsupported,
            "is another version than the one WordPerch knows, so its voice stays off",
        ),
        "no_status" => (Problem::Unavailable, "never said it was ready"),
        "not_started" => (Problem::Unavailable, "did not start its voice in time"),
        "not_listening" => (Problem::Unavailable, "did not open the microphone"),
        "refused" => (Problem::Unavailable, "does not offer live voice to this account"),
        "asks_permission" => (
            Problem::NotAllowed,
            "asked for a permission, which WordPerch never gives during a conversation",
        ),
        "unknown_page" => (
            Problem::Unsupported,
            "showed a screen WordPerch doesn't know, so its voice was stopped",
        ),
        "changed_page" => (
            Problem::Unsupported,
            "asked its first question differently than WordPerch knows, so its voice was stopped",
        ),
        "unanswered_question" => (Problem::Account, "has a question for you to answer in WordPerch first"),
        _ => (Problem::Failed, "could not carry on the conversation"),
    }
}
