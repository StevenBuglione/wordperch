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

pub(crate) fn quiet(reader: &str, book: &str) {
    for trace in opened().values() {
        trace.quiet(reader, book);
    }
}

pub fn telling(turn: &str, reader: &str) -> Option<(Trace, Development)> {
    let trace = trace_of(turn)?;
    if let Some(development) = development(reader) {
        trace.develop(development);
    }
    let development = trace.development()?.clone();
    Some((trace, development))
}

#[derive(Default)]
struct Tooling {
    open: u32,
    since: Option<Instant>,
    took: Duration,
    last: Option<Duration>,
}

impl Tooling {
    fn began(&mut self) {
        self.open += 1;
        self.since.get_or_insert_with(Instant::now);
    }

    fn ended(&mut self, at: Duration) {
        self.open = self.open.saturating_sub(1);
        if self.open == 0
            && let Some(since) = self.since.take()
        {
            self.took += since.elapsed();
            self.last = Some(at);
        }
    }
}

#[derive(Default)]
struct Heard {
    prompt: Option<Record>,
    sent: Option<Duration>,
    first_thought: Option<Duration>,
    first: Option<Duration>,
    last: Option<Duration>,
    pieces: u32,
    tooling: Tooling,
    thinking: String,
    thoughts: u32,
    amid: bool,
    held: Option<Label>,
    answer: String,
    tools: u32,
    ending: Option<Outcome>,
    ended: bool,
}

pub struct Turn {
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
pub struct Begun<'a> {
    pub id: &'a str,
    pub reader: Option<&'a str>,
    pub task: &'static str,
    pub book: Option<&'a str>,
    pub thread: Option<&'a str>,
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
    pub notes: Option<&'a str>,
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
    pub fn begin(begun: Begun<'_>) -> Self {
        let Begun {
            id,
            reader,
            task,
            book,
            thread,
        } = begun;
        let trace = current().unwrap_or_else(Trace::fresh).turn(reader, book);
        if let Some(development) = reader.and_then(development) {
            trace.develop(development);
        }
        let turn = Self {
            thread: thread.map(Into::into),
            task: Label::new(task),
            trace,
            started: Instant::now(),
            heard: Mutex::default(),
        };
        turn.known_as(id);
        turn
    }

    pub fn known_as(&self, id: &str) {
        let mut opened = opened();
        if opened.len() < OPEN {
            opened.entry(id.to_owned()).or_insert_with(|| self.trace.clone());
        }
    }

    fn close(&self) {
        opened().retain(|_, trace| trace.span() != self.trace.span());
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
            .content(development, "wordperch.notes", asked.notes.unwrap_or_default())
            .content(development, "wordperch.tools", &asked.tools.join(", "))
            .content(development, "wordperch.language", asked.language);
        self.heard().prompt = Some(record);
    }

    pub fn sent(&self) {
        let mut held = self.heard();
        held.sent = Some(self.started.elapsed());
        let prompt = held.prompt.take();
        drop(held);
        if let Some(prompt) = prompt.filter(|_| self.trace.development().is_some()) {
            crate::send(prompt);
        }
    }

    pub fn thinks(&self) {
        let mut held = self.heard();
        if held.first_thought.is_none() {
            held.first_thought = Some(self.started.elapsed());
        }
        if !std::mem::replace(&mut held.amid, true) {
            held.thoughts += 1;
        }
    }

    pub fn thought(&self, delta: &str) {
        let before = self.heard().thoughts;
        self.thinks();
        if self.trace.development().is_none() {
            return;
        }
        let mut held = self.heard();
        if held.thoughts > before && !held.thinking.is_empty() {
            heard(&mut held.thinking, "\n\n");
        }
        heard(&mut held.thinking, delta);
    }

    pub fn held_back(&self, why: &'static str) {
        self.heard().held.get_or_insert(Label::new(why));
    }

    pub fn ending(&self, outcome: Outcome) {
        self.heard().ending.get_or_insert(outcome);
    }

    pub fn said(&self, delta: &str) {
        let mut held = self.heard();
        held.amid = false;
        let at = self.started.elapsed();
        held.first.get_or_insert(at);
        held.last = Some(at);
        held.pieces += 1;
        if self.trace.development().is_some() {
            heard(&mut held.answer, delta);
        }
    }

    pub fn used_tool(&self) {
        let mut held = self.heard();
        held.amid = false;
        held.tools += 1;
        held.tooling.began();
    }

    pub fn tool_ended(&self) {
        let at = self.started.elapsed();
        self.heard().tooling.ended(at);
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
        self.close();
        let outcome = heard.ending.unwrap_or(ended.outcome);
        let unkept = !heard.answer.is_empty() && outcome != Outcome::Done;
        crate::metric::observe("gen_ai.client.operation.duration", self.task, outcome, took);
        if let Some(first) = heard.first {
            crate::metric::observe("wordperch.ai.first_word", self.task, outcome, first);
        }
        let why = ended.problem.and_then(|_| self.trace.why());
        let pace = self.trace.pace();
        let filled = |record: Record| {
            let record = pace
                .told(record)
                .of(&self.trace)
                .with("gen_ai.operation.name", self.task)
                .maybe("gen_ai.provider.name", ended.provider.map(Name::of))
                .maybe("gen_ai.request.model", ended.model.map(Name::of))
                .with("wordperch.outcome", outcome.label())
                .maybe("error.type", ended.problem.map(Name::of))
                .maybe("wordperch.ai.asked.ms", heard.sent)
                .maybe("wordperch.ai.first_thought.ms", heard.first_thought)
                .maybe("wordperch.ai.tools.ms", heard.tooling.last.map(|_| heard.tooling.took))
                .maybe("wordperch.ai.last_tool.ms", heard.tooling.last)
                .maybe("wordperch.ai.first_word.ms", heard.first)
                .maybe("wordperch.ai.last_word.ms", heard.last)
                .with("wordperch.ai.pieces", heard.pieces)
                .with("wordperch.ai.tools", heard.tools)
                .with("wordperch.ai.thoughts", heard.thoughts)
                .maybe("wordperch.ai.thinking.held_back", heard.held)
                .maybe("wordperch.ai.answer.held_back", unkept.then(|| outcome.label()))
                .with("wordperch.ai.passages", ended.passages)
                .with("wordperch.ai.notes", ended.notes)
                .severity(outcome.severity())
                .span(took);
            match why.clone() {
                Some(why) => why.told(record),
                None => record,
            }
        };
        crate::send(filled(Record::everyday("turn")));
        let Some(development) = self.trace.development() else {
            return;
        };
        if !heard.thinking.is_empty() && outcome != Outcome::Refused {
            crate::send(
                self.told(development, "thinking")
                    .content(development, "message", &heard.thinking),
            );
        }
        if outcome == Outcome::Done && !heard.answer.is_empty() {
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
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::{Forget, develop, drain, forget};
    use crate::pace::Stage;
    use crate::record::{Field, Level, Severity};

    const ASKED: Asked<'static> = Asked {
        provider: "claude",
        model: Some("claude-opus-5"),
        question: Some("Who is Ishmael?"),
        passages: &[],
        earlier: "",
        about: None,
        known: None,
        notes: None,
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

    const fn begun<'a>(id: &'a str, reader: &'a str) -> Begun<'a> {
        Begun {
            id,
            reader: Some(reader),
            task: "ask",
            book: Some("book-1"),
            thread: Some("thread-1"),
        }
    }

    fn ending(outcome: Outcome) -> Ended<'static> {
        Ended { outcome, ..DONE }
    }

    fn told(records: &[Record]) -> Vec<&'static str> {
        records.iter().map(|record| record.kind().as_str()).collect()
    }

    fn field(record: &Record, name: &str) -> Option<Field> {
        let found = record.fields().iter().find(|(label, _)| label.as_str() == name);
        found.map(|(_, field)| field.clone())
    }

    fn run(reader: &str) -> Vec<Record> {
        let turn = Turn::begin(begun("turn-1", reader));
        assert_eq!(trace_of("turn-1").unwrap().id(), turn.trace().id());
        turn.asked(ASKED);
        turn.sent();
        turn.thought("The narrator, ");
        turn.thought("surely.");
        turn.used_tool();
        turn.thought("Yes.");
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
        assert_eq!(everyday[0].book(), None);
        assert!(!format!("{everyday:?}").contains("Ishmael"));
        assert_eq!(field(&everyday[0], "wordperch.ai.tools"), Some(Field::Number(1)));
        assert_eq!(field(&everyday[0], "wordperch.ai.thoughts"), Some(Field::Number(2)));
        assert_eq!(field(&everyday[0], "wordperch.ai.pieces"), Some(Field::Number(2)));
        let full = run("ann");
        assert_eq!(told(&full), ["prompt", "turn", "thinking", "answer", "turn"]);
        let Some(Field::Content(thinking)) = field(&full[2], "message") else {
            panic!("{full:?}")
        };
        assert_eq!(thinking.as_str(), "The narrator, surely.\n\nYes.");
        assert_eq!(full[2].book(), Some("book-1"));
    }

    #[test]
    fn the_everyday_record_says_where_the_time_went() {
        let turn = Turn::begin(begun("turn-8", "bo"));
        turn.sent();
        let millis = Duration::from_millis;
        for (stage, took) in [
            (Stage::Checks, 20),
            (Stage::Container, 300),
            (Stage::Program, 900),
            (Stage::Session, 400),
            (Stage::Model, 5_000),
        ] {
            turn.trace().child().took(stage, millis(took));
        }
        turn.used_tool();
        turn.used_tool();
        let working = Instant::now();
        while working.elapsed() < millis(20) {
            std::hint::spin_loop();
        }
        turn.tool_ended();
        turn.tool_ended();
        turn.tool_ended();
        turn.said("He tells");
        turn.ended(DONE);
        let [record] = drain().records.try_into().unwrap();
        let number = |name| match field(&record, name) {
            Some(Field::Number(number)) => number,
            other => panic!("{name}: {other:?}"),
        };
        for (name, took) in [
            ("wordperch.ai.checks.ms", 20),
            ("wordperch.ai.container.ms", 300),
            ("wordperch.ai.program.ms", 900),
            ("wordperch.ai.session.ms", 400),
            ("wordperch.ai.model.ms", 5_000),
        ] {
            assert_eq!(number(name), took, "{name}");
        }
        let tools = number("wordperch.ai.tools.ms");
        assert!((20..5_000).contains(&tools), "two tools at once count once: {tools}");
        assert!(number("wordperch.ai.last_tool.ms") >= tools);
        assert!(number("wordperch.ai.first_word.ms") >= number("wordperch.ai.last_tool.ms"));
        assert!(number("wordperch.ai.last_word.ms") >= number("wordperch.ai.asked.ms"));
        assert_eq!(field(&record, "wordperch.ai.first_thought.ms"), None);
        turn.trace().starts_over();
        assert_eq!(turn.trace().pace(), crate::pace::Pace::default());
    }

    #[test]
    fn a_turn_stops_recording_when_the_mode_ends() {
        develop([("ann".to_owned(), i64::MAX)]);
        let turn = Turn::begin(begun("turn-2", "ann"));
        turn.said("before");
        develop([]);
        turn.said("after");
        turn.ended(DONE);
        let records = drain().records;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].level(), &Level::Everyday);
    }

    #[test]
    fn a_question_that_was_never_sent_and_words_that_were_refused_are_not_recorded() {
        develop([("ann".to_owned(), i64::MAX)]);
        let turn = Turn::begin(begun("turn-3", "ann"));
        turn.asked(ASKED);
        turn.thought("Later he drowns.");
        turn.said("He drowns.");
        turn.held_back("unread");
        turn.ended(ending(Outcome::Refused));
        let records = drain().records;
        assert_eq!(told(&records), ["turn", "turn"]);
        for record in &records {
            assert_eq!(record.shown_severity(), Severity::Warn);
            let held = |name| field(record, name);
            assert_eq!(
                held("wordperch.ai.thinking.held_back"),
                Some(Label::new("unread").into())
            );
            assert_eq!(
                held("wordperch.ai.answer.held_back"),
                Some(Label::new("refused").into())
            );
        }
    }

    #[test]
    fn an_answer_that_never_finished_keeps_its_thinking_and_says_how_it_ended() {
        develop([("ann".to_owned(), i64::MAX)]);
        for (outcome, label) in [
            (Outcome::Stopped, "stopped"),
            (Outcome::Blank, "blank"),
            (Outcome::TooManySteps, "too_many_steps"),
            (Outcome::TooMuchText, "too_much_text"),
            (Outcome::OutOfTime, "out_of_time"),
        ] {
            let turn = Turn::begin(begun("turn-4", "ann"));
            turn.thought("The narrator.");
            turn.said("He tells");
            turn.ending(outcome);
            turn.ended(ending(Outcome::Failed));
            let records = drain().records;
            assert_eq!(told(&records), ["turn", "thinking", "turn"], "{label}");
            assert_eq!(field(&records[0], "wordperch.outcome"), Some(Label::new(label).into()));
            assert_ne!(records[0].shown_severity(), Severity::Error, "{label}");
        }
    }

    #[test]
    fn a_book_made_private_silences_its_own_turns_and_their_tools() {
        develop([("ann".to_owned(), i64::MAX), ("bo".to_owned(), i64::MAX)]);
        let turn = Turn::begin(begun("turn-5", "ann"));
        turn.known_as("receipt-5");
        let tool = trace_of("receipt-5").unwrap().child();
        let another = Turn::begin(begun("turn-6", "bo"));
        turn.thought("before");
        forget(Forget::Book {
            reader: "ann".to_owned(),
            book: "book-1".to_owned(),
        });
        assert!(tool.development().is_none());
        assert!(telling("receipt-5", "ann").is_none());
        assert!(telling("turn-6", "bo").is_some());
        turn.said("after");
        turn.ended(DONE);
        another.said("kept");
        another.ended(DONE);
        assert!(trace_of("receipt-5").is_none());
        assert_eq!(told(&drain().records), ["turn", "turn", "answer", "turn"]);
    }

    #[test]
    fn a_second_turn_with_the_same_id_leaves_the_first_one_known() {
        let first = Turn::begin(begun("turn-7", "ann"));
        drop(Turn::begin(begun("turn-7", "ann")));
        assert_eq!(trace_of("turn-7").unwrap().span(), first.trace().span());
    }
}
