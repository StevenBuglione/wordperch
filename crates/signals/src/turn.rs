use std::collections::HashMap;
use std::fmt;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::event::{Failed, Outcome};
use crate::hub::{Development, development};
use crate::record::Record;
use crate::trace::{Trace, current};
use crate::word::{CONTENT, Label, Name};

const OPEN: usize = 512;

static OPENED: LazyLock<Mutex<HashMap<String, Trace>>> = LazyLock::new(Mutex::default);

fn opened() -> MutexGuard<'static, HashMap<String, Trace>> {
    OPENED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn trace_of(turn: &str) -> Option<Trace> {
    opened().get(turn).cloned()
}

#[derive(Default)]
struct Heard {
    first: Option<Duration>,
    thinking: String,
    answer: String,
    tools: u32,
    ended: bool,
}

pub struct Turn {
    id: Box<str>,
    thread: Option<Box<str>>,
    task: Label,
    trace: Trace,
    started: Instant,
    heard: Mutex<Heard>,
}

impl fmt::Debug for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Turn")
            .field("task", &self.task)
            .field("trace", &self.trace.id())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub provider: &'a str,
    pub model: Option<&'a str>,
    pub question: Option<&'a str>,
    pub passages: &'a [String],
    pub earlier: &'a str,
    pub about: Option<&'a str>,
    pub known: Option<&'a str>,
    pub tools: &'a [String],
    pub language: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Ended<'a> {
    pub provider: Option<&'a str>,
    pub model: Option<&'a str>,
    pub outcome: Outcome,
    pub problem: Option<&'a str>,
    pub passages: u32,
    pub notes: u32,
}

fn heard(into: &mut String, delta: &str) {
    if into.len() < CONTENT {
        into.push_str(delta);
    }
}

impl Turn {
    pub fn begin(id: &str, reader: Option<&str>, task: &'static str, thread: Option<&str>) -> Self {
        let trace = current().map_or_else(Trace::fresh, |trace| trace.child());
        if let Some(development) = reader.and_then(development) {
            trace.develop(development);
        }
        let mut opened = opened();
        if opened.len() < OPEN {
            opened.insert(id.to_owned(), trace.clone());
        }
        drop(opened);
        Self {
            id: id.into(),
            thread: thread.map(Into::into),
            task: Label::new(task),
            trace,
            started: Instant::now(),
            heard: Mutex::default(),
        }
    }

    pub fn trace(&self) -> &Trace {
        &self.trace
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn told(&self, development: &Development, kind: &'static str) -> Record {
        let mut record = Record::development(development, kind).part_of(&self.trace);
        record.thread.clone_from(&self.thread);
        record.with("gen_ai.operation.name", self.task)
    }

    pub fn asked(&self, asked: Asked<'_>) {
        let Some(development) = self.trace.development() else {
            return;
        };
        let record = self
            .told(development, "prompt")
            .with("gen_ai.provider.name", Name::of(asked.provider))
            .maybe("gen_ai.request.model", asked.model.map(Name::of))
            .content(development, "wordperch.question", asked.question.unwrap_or_default())
            .content(development, "wordperch.passages", &asked.passages.join("\n\n"))
            .content(development, "wordperch.earlier", asked.earlier)
            .content(development, "wordperch.about", asked.about.unwrap_or_default())
            .content(development, "wordperch.known", asked.known.unwrap_or_default())
            .content(development, "wordperch.tools", &asked.tools.join(", "))
            .content(development, "wordperch.language", asked.language);
        crate::send(record);
    }

    pub fn thought(&self, delta: &str) {
        if self.trace.development().is_some() {
            heard(&mut self.heard().thinking, delta);
        }
    }

    pub fn said(&self, delta: &str) {
        let mut held = self.heard();
        if held.first.is_none() {
            held.first = Some(self.started.elapsed());
        }
        if self.trace.development().is_some() {
            heard(&mut held.answer, delta);
        }
    }

    pub fn used_tool(&self) {
        self.heard().tools += 1;
    }

    pub fn failed(&self, text: &str) {
        if let Some(development) = self.trace.development() {
            let mut record = Failed::of(development, "ai", text).part_of(&self.trace);
            record.thread.clone_from(&self.thread);
            crate::send(record);
        }
    }

    pub fn ended(&self, ended: Ended<'_>) {
        let took = self.started.elapsed();
        let mut held = self.heard();
        if std::mem::replace(&mut held.ended, true) {
            return;
        }
        let heard = Heard {
            ended: true,
            ..std::mem::take(&mut *held)
        };
        held.ended = true;
        drop(held);
        opened().remove(&*self.id);
        crate::metric::observe("gen_ai.client.operation.duration", self.task, ended.outcome, took);
        if let Some(first) = heard.first {
            crate::metric::observe("wordperch.ai.first_word", self.task, ended.outcome, first);
        }
        let filled = |record: Record| {
            record
                .of(&self.trace)
                .with("gen_ai.operation.name", self.task)
                .maybe("gen_ai.provider.name", ended.provider.map(Name::of))
                .maybe("gen_ai.request.model", ended.model.map(Name::of))
                .with("wordperch.outcome", ended.outcome.label())
                .maybe("error.type", ended.problem.map(Name::of))
                .maybe("wordperch.ai.first_word.ms", heard.first)
                .with("wordperch.ai.tools", heard.tools)
                .with("wordperch.ai.passages", ended.passages)
                .with("wordperch.ai.notes", ended.notes)
                .severity(match ended.outcome {
                    Outcome::Done | Outcome::Stopped => crate::record::Severity::Info,
                    Outcome::Refused => crate::record::Severity::Warn,
                    Outcome::Failed => crate::record::Severity::Error,
                })
                .span(took)
        };
        crate::send(filled(Record::everyday("turn")));
        let Some(development) = self.trace.development() else {
            return;
        };
        if !heard.thinking.is_empty() {
            crate::send(
                self.told(development, "thinking")
                    .content(development, "message", &heard.thinking),
            );
        }
        if !heard.answer.is_empty() {
            crate::send(
                self.told(development, "answer")
                    .content(development, "message", &heard.answer),
            );
        }
        let mut record = filled(Record::development(development, "turn"));
        record.thread.clone_from(&self.thread);
        crate::send(record);
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        opened().remove(&*self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::{develop, drain};
    use crate::record::Level;

    const ASKED: Asked<'static> = Asked {
        provider: "claude",
        model: Some("claude-opus-5"),
        question: Some("Who is Ishmael?"),
        passages: &[],
        earlier: "",
        about: None,
        known: None,
        tools: &[],
        language: "en",
    };

    const DONE: Ended<'static> = Ended {
        provider: Some("claude"),
        model: Some("claude-opus-5"),
        outcome: Outcome::Done,
        problem: None,
        passages: 2,
        notes: 0,
    };

    fn run(reader: &str) -> Vec<Record> {
        let turn = Turn::begin("turn-1", Some(reader), "ask", Some("thread-1"));
        assert_eq!(trace_of("turn-1").unwrap().id(), turn.trace().id());
        turn.asked(ASKED);
        turn.thought("The narrator, ");
        turn.thought("surely.");
        turn.said("He tells ");
        turn.said("the story.");
        turn.ended(DONE);
        turn.ended(DONE);
        assert!(trace_of("turn-1").is_none());
        let id = turn.trace().id();
        let records = drain().records;
        assert!(records.iter().all(|record| record.trace().0 == Some(id)));
        records
    }

    #[test]
    fn a_turn_is_told_in_full_only_to_the_account_in_development_mode() {
        develop([("ann".to_owned(), i64::MAX)]);
        let everyday = run("bo");
        assert_eq!(everyday.len(), 1);
        assert_eq!(everyday[0].level(), &Level::Everyday);
        assert!(!format!("{everyday:?}").contains("Ishmael"));
        let kinds: Vec<_> = run("ann").iter().map(|r| r.kind().as_str()).collect();
        assert_eq!(kinds, ["prompt", "turn", "thinking", "answer", "turn"]);
    }

    #[test]
    fn a_turn_stops_recording_when_the_mode_ends() {
        develop([("ann".to_owned(), i64::MAX)]);
        let turn = Turn::begin("turn-2", Some("ann"), "ask", None);
        turn.said("before");
        develop([]);
        turn.said("after");
        turn.ended(DONE);
        let records = drain().records;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].level(), &Level::Everyday);
    }
}
