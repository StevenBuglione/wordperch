use wordperch_core::utf16;

use super::{MAX_CALLS, MAX_REASONING, MAX_TRAILS, one_line};
use crate::tasks::model::{Part, ReasoningSource, ReasoningState, ToolCall, ToolState};

#[derive(Debug, Default)]
pub(crate) struct Trail {
    reasoning: String,
    reasoning_units: usize,
    source: Option<ReasoningSource>,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    calls: Vec<Called>,
}

#[derive(Debug)]
struct Called {
    call: ToolCall,
    at: i64,
}

const UNFINISHED: &str = "Not finished";

fn seconds(from: i64, to: i64) -> i32 {
    i32::try_from((to - from + 500) / 1000).unwrap_or(i32::MAX)
}

pub(crate) fn short(call: ToolCall) -> ToolCall {
    ToolCall {
        label: one_line(&call.label, 120),
        input: one_line(&call.input, 160),
        result: call.result.as_deref().map(|r| one_line(r, 160)),
        ..call
    }
}

impl Trail {
    pub(crate) fn thought(&mut self, delta: &str, from: ReasoningSource, at: i64) {
        self.started_at.get_or_insert(at);
        if from == ReasoningSource::Summary {
            self.source = Some(from);
        }
        if self.reasoning_units < MAX_REASONING {
            let kept = utf16::take(delta, MAX_REASONING - self.reasoning_units);
            self.reasoning_units += utf16::utf16_len(&kept);
            self.reasoning.push_str(&kept);
        }
    }

    pub(crate) fn answered(&mut self, at: i64) {
        if self.started_at.is_some() && self.ended_at.is_none() {
            self.ended_at = Some(at);
        }
    }

    pub(crate) fn call(&mut self, call: ToolCall, at: i64) -> ToolCall {
        let mut call = short(call);
        if let Some(known) = self.calls.iter_mut().find(|c| c.call.call_id == call.call_id) {
            if call.state != ToolState::Running && call.seconds.is_none() {
                call.seconds = Some(seconds(known.at, at)).filter(|taken| *taken > 0);
            }
            known.call = call.clone();
        } else if self.calls.len() < MAX_CALLS {
            self.calls.push(Called { call: call.clone(), at });
        }
        call
    }

    pub(crate) fn parts(&self, at: i64) -> Vec<Part> {
        let mut parts = Vec::new();
        if let Some(started) = self.started_at
            && !utf16::is_blank(&self.reasoning)
        {
            let seconds = seconds(started, self.ended_at.unwrap_or(at)).max(1);
            parts.push(Part::Reasoning {
                text: utf16::trim(&self.reasoning).to_owned(),
                seconds: Some(seconds),
                state: ReasoningState::Done,
                source: self.source.unwrap_or_default(),
                started_at: Some(started),
            });
        }
        parts.extend(self.calls.iter().map(|called| {
            let mut call = called.call.clone();
            if call.state == ToolState::Running {
                call.state = ToolState::Failed;
                call.result.get_or_insert_with(|| UNFINISHED.to_owned());
            }
            Part::ToolCall(call)
        }));
        parts
    }
}

#[derive(Debug, Default)]
pub(super) struct Trails(Vec<(String, Trail)>);

impl Trails {
    pub(super) fn get_or_insert(&mut self, id: &str) -> Option<&mut Trail> {
        let at = if let Some(at) = self.0.iter().position(|(k, _)| k == id) {
            at
        } else {
            self.0.push((id.to_owned(), Trail::default()));
            if self.0.len() > MAX_TRAILS {
                self.0.remove(0);
            }
            self.0.len() - 1
        };
        self.0.get_mut(at).map(|(_, trail)| trail)
    }

    pub(super) fn get(&mut self, id: &str) -> Option<&mut Trail> {
        self.0.iter_mut().find(|(k, _)| k == id).map(|(_, t)| t)
    }

    pub(super) fn remove(&mut self, id: &str) -> Option<Trail> {
        let at = self.0.iter().position(|(k, _)| k == id)?;
        Some(self.0.remove(at).1)
    }
}
