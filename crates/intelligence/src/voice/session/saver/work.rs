use serde::Deserialize as _;
use serde_json::Value;

use crate::tasks::model::{Part, ReasoningSource};
use crate::tasks::store::Trail;

#[derive(Debug, Default)]
pub(super) struct Work {
    trail: Trail,
    open: bool,
    running: bool,
    answer: Option<u32>,
}

impl Work {
    pub(super) fn begins(&mut self) {
        (self.open, self.running) = (true, true);
    }

    pub(super) const fn ends(&mut self) {
        self.running = false;
    }

    pub(super) const fn unanswered(&self) -> bool {
        self.open && self.answer.is_none()
    }

    pub(super) fn is_for(&self, answer: u32) -> bool {
        self.answer == Some(answer)
    }

    pub(super) const fn joins(&mut self, answer: u32) {
        if self.unanswered() {
            self.answer = Some(answer);
        }
    }

    pub(super) fn answered(&mut self, answer: u32, at: i64) {
        if self.is_for(answer) {
            self.trail.answered(at);
        }
    }

    pub(super) fn take(&mut self, at: i64) -> (Option<u32>, Vec<Part>) {
        let next = Self {
            open: self.running,
            running: self.running,
            ..Self::default()
        };
        let done = std::mem::replace(self, next);
        (done.answer, done.trail.parts(at))
    }

    pub(super) fn shared(&mut self, frame: &Value, at: i64) {
        if !self.open {
            return;
        }
        if let Some(words) = frame["text"].as_str().filter(|_| frame["type"] == "thinking") {
            let source = if frame["source"] == "summary" {
                ReasoningSource::Summary
            } else {
                ReasoningSource::Raw
            };
            self.trail.thought(words, source, at);
        }
        let call = frame.get("call").filter(|_| frame["type"] == "step");
        if let Some(Ok(Part::ToolCall(call))) = call.map(Part::deserialize) {
            self.trail.call(call, at);
        }
    }
}
