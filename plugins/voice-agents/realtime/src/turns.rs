use serde_json::{Value, json};
use wordperch_harness::{AnswerAudio, AnswerPiece, HeardPiece, Output, Replies};

const MOST_HELD: usize = 960_000;
const UNHEARD: &str = "…";

#[derive(Debug, Default)]
pub(crate) struct Answers {
    newest: u32,
    response: Option<String>,
    said: String,
    half: Option<u8>,
    expected: u32,
    unwanted: u32,
    follow: bool,
    muted: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Done {
    pub(crate) answer: u32,
    pub(crate) said: String,
    pub(crate) follow: bool,
}

impl Answers {
    pub(crate) const fn asks(&mut self) {
        self.muted = false;
    }

    pub(crate) const fn expect(&mut self) {
        self.expected += 1;
    }

    pub(crate) const fn unasked(&mut self) {
        self.expected = self.expected.saturating_sub(1);
        self.unwanted = self.unwanted.saturating_sub(1);
    }

    pub(crate) fn created(&mut self, id: &str) -> Option<Value> {
        let follows = std::mem::take(&mut self.follow);
        self.expected = self.expected.saturating_sub(1);
        if self.unwanted > 0 || self.muted {
            self.unwanted = self.unwanted.saturating_sub(1);
            return Some(json!({"type": "response.cancel", "response_id": id}));
        }
        if !follows {
            self.newest += 1;
            self.said.clear();
        }
        self.half = None;
        self.response = Some(id.to_owned());
        None
    }

    pub(crate) fn number(&self, response: &str) -> Option<u32> {
        let current = self.response.as_deref()?;
        (response.is_empty() || response == current).then_some(self.newest)
    }

    pub(crate) fn says(&mut self, response: &str, piece: &str) -> Option<u32> {
        let answer = self.number(response)?;
        self.said.push_str(piece);
        Some(answer)
    }

    pub(crate) fn whole(&mut self, sound: Vec<u8>) -> Vec<u8> {
        let mut whole: Vec<u8> = self.half.take().into_iter().chain(sound).collect();
        if !whole.len().is_multiple_of(2) {
            self.half = whole.pop();
        }
        whole
    }

    pub(crate) const fn follows(&mut self) {
        self.follow = true;
    }

    pub(crate) fn done(&mut self, response: &str) -> Option<Done> {
        let answer = self.number(response)?;
        self.response = None;
        if self.follow {
            self.expected += 1;
        }
        Some(Done {
            answer,
            said: if self.follow {
                String::new()
            } else {
                std::mem::take(&mut self.said)
            },
            follow: self.follow,
        })
    }

    pub(crate) fn interrupt(&mut self) -> Option<Value> {
        let running = self.response.take();
        let asked = running.is_some() || self.expected > 0;
        self.unwanted = self.expected;
        self.muted = true;
        self.follow = false;
        self.said.clear();
        asked.then(|| match running {
            Some(id) if !id.is_empty() => json!({"type": "response.cancel", "response_id": id}),
            Some(_) | None => json!({"type": "response.cancel"}),
        })
    }
}

pub(crate) const fn sound(answer: u32, pcm: Vec<u8>) -> Output {
    Output::Audio(AnswerAudio { answer, pcm })
}

pub(crate) fn words(answer: u32, text: &str, last: bool) -> Output {
    Output::Answer(AnswerPiece {
        answer,
        text: text.to_owned(),
        last,
    })
}

#[derive(Debug, Default)]
pub(crate) struct Hearing {
    turn: u32,
    item: Option<String>,
    waiting: bool,
    finished: Option<u32>,
    held: Vec<Output>,
    size: usize,
}

impl Hearing {
    pub(crate) fn starts(&mut self, item: &str) {
        if self.item.as_deref() != Some(item) {
            self.turn += 1;
            self.item = Some(item.to_owned());
            self.waiting = false;
            self.finished = None;
        }
    }

    pub(crate) fn waits(&mut self, item: &str) -> bool {
        self.starts(item);
        self.waiting = self.finished != Some(self.turn);
        true
    }

    pub(crate) fn piece(&mut self, item: &str, text: &str, replies: &mut Replies) {
        if self.item.as_deref() == Some(item) && self.finished != Some(self.turn) {
            self.tell(text, false, replies);
        }
    }

    pub(crate) fn line(&mut self, item: &str, text: &str, replies: &mut Replies) {
        if self.item.as_deref() == Some(item) && self.finished != Some(self.turn) {
            self.tell(text, true, replies);
            self.finished = Some(self.turn);
            self.waiting = false;
            self.size = 0;
            self.held.drain(..).for_each(|output| replies.push(output));
        }
    }

    pub(crate) fn unheard(&mut self, item: &str, replies: &mut Replies) {
        self.line(item, UNHEARD, replies);
    }

    pub(crate) fn release(&mut self, replies: &mut Replies) {
        if self.waiting
            && let Some(item) = self.item.clone()
        {
            self.unheard(&item, replies);
        }
    }

    pub(crate) fn after(&mut self, output: Output, replies: &mut Replies) {
        if !self.waiting {
            replies.push(output);
            return;
        }
        if let Output::Audio(sound) = &output {
            self.size += sound.pcm.len();
        }
        self.held.push(output);
        if self.size > MOST_HELD {
            self.release(replies);
        }
    }

    pub(crate) fn propose(&mut self, action: String, replies: &mut Replies) {
        let turn = self.turn;
        if self.waiting || self.finished == Some(turn) {
            self.after(crate::proposal(action, turn), replies);
        }
    }

    pub(crate) fn interrupt(&mut self) {
        self.waiting = false;
        self.finished = Some(self.turn);
        self.held.clear();
        self.size = 0;
    }

    fn tell(&self, text: &str, last: bool, replies: &mut Replies) {
        replies.push(Output::Heard(HeardPiece {
            turn: self.turn,
            text: text.to_owned(),
            last,
        }));
    }
}
