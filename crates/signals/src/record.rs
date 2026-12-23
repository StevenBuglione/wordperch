use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::device::Stack;
use crate::hub::Development;
use crate::trace::{SpanId, Trace, TraceId, current};
use crate::word::{Content, Id, Label, Name};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Info,
    Warn,
    Error,
}

impl Severity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Label(Label),
    Name(Name),
    Number(i64),
    Flag(bool),
    Id(Id),
    Stack(Stack),
    Content(Content),
}

impl From<Label> for Field {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<Name> for Field {
    fn from(value: Name) -> Self {
        Self::Name(value)
    }
}

impl From<Id> for Field {
    fn from(value: Id) -> Self {
        Self::Id(value)
    }
}

impl From<Content> for Field {
    fn from(value: Content) -> Self {
        Self::Content(value)
    }
}

impl From<Stack> for Field {
    fn from(value: Stack) -> Self {
        Self::Stack(value)
    }
}

impl From<i64> for Field {
    fn from(value: i64) -> Self {
        Self::Number(value)
    }
}

impl From<u32> for Field {
    fn from(value: u32) -> Self {
        Self::Number(value.into())
    }
}

impl From<u16> for Field {
    fn from(value: u16) -> Self {
        Self::Number(value.into())
    }
}

impl From<bool> for Field {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl From<Duration> for Field {
    fn from(value: Duration) -> Self {
        Self::Number(millis(value))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    Everyday,
    Development { reader: Box<str> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reporter {
    pub reader: Box<str>,
    pub device: Box<str>,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub(crate) level: Level,
    pub(crate) kind: Label,
    pub(crate) severity: Severity,
    pub(crate) at: i64,
    pub(crate) took: Option<Duration>,
    pub(crate) trace: Option<TraceId>,
    pub(crate) span: Option<SpanId>,
    pub(crate) parent: Option<SpanId>,
    pub(crate) reporter: Option<Reporter>,
    pub(crate) thread: Option<Box<str>>,
    pub(crate) book: Option<Box<str>>,
    pub(crate) fields: Vec<(Label, Field)>,
    pub(crate) stored: bool,
}

pub fn millis(took: Duration) -> i64 {
    i64::try_from(took.as_millis()).unwrap_or(i64::MAX)
}

pub(crate) fn micros(took: Duration) -> u64 {
    u64::try_from(took.as_micros()).unwrap_or(u64::MAX)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, millis)
}

impl Record {
    fn new(level: Level, kind: &'static str) -> Self {
        let trace = current();
        let mut record = Self {
            level,
            kind: Label::new(kind),
            severity: Severity::Info,
            at: now(),
            took: None,
            trace: None,
            span: None,
            parent: None,
            reporter: None,
            thread: None,
            book: None,
            fields: Vec::new(),
            stored: true,
        };
        if let Some(trace) = trace {
            record.trace = Some(trace.id());
            record.parent = Some(trace.span());
            record.about(&trace);
        }
        record
    }

    fn about(&mut self, trace: &Trace) {
        if self.level != Level::Everyday {
            self.book = trace.book().map(Into::into);
        }
    }

    pub(crate) fn everyday(kind: &'static str) -> Self {
        Self::new(Level::Everyday, kind)
    }

    pub(crate) fn development(development: &Development, kind: &'static str) -> Self {
        let reader = development.reader().into();
        Self::new(Level::Development { reader }, kind)
    }

    pub(crate) fn of(mut self, trace: &Trace) -> Self {
        self.trace = Some(trace.id());
        self.span = Some(trace.span());
        self.parent = trace.parent();
        self.about(trace);
        self
    }

    pub(crate) fn part_of(mut self, trace: &Trace) -> Self {
        self.trace = Some(trace.id());
        self.span = None;
        self.parent = Some(trace.span());
        self.about(trace);
        self
    }

    pub(crate) fn span(mut self, took: Duration) -> Self {
        if self.span.is_none() {
            self.span = Some(SpanId::fresh());
        }
        self.took = Some(took);
        self.at -= millis(took);
        self
    }

    pub(crate) fn severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    pub(crate) fn with(mut self, name: &'static str, value: impl Into<Field>) -> Self {
        self.fields.push((Label::new(name), value.into()));
        self
    }

    pub(crate) fn maybe(self, name: &'static str, value: Option<impl Into<Field>>) -> Self {
        match value {
            Some(value) => self.with(name, value),
            None => self,
        }
    }

    pub(crate) fn content(self, development: &Development, name: &'static str, text: &str) -> Self {
        if text.is_empty() {
            return self;
        }
        self.with(name, Content::of(development, text))
    }

    pub fn level(&self) -> &Level {
        &self.level
    }

    pub fn kind(&self) -> Label {
        self.kind
    }

    pub fn shown_severity(&self) -> Severity {
        self.severity
    }

    pub fn at(&self) -> i64 {
        self.at
    }

    pub fn took(&self) -> Option<Duration> {
        self.took
    }

    pub fn trace(&self) -> (Option<TraceId>, Option<SpanId>, Option<SpanId>) {
        (self.trace, self.span, self.parent)
    }

    pub fn reporter(&self) -> Option<&Reporter> {
        self.reporter.as_ref()
    }

    pub fn thread(&self) -> Option<&str> {
        self.thread.as_deref()
    }

    pub fn book(&self) -> Option<&str> {
        self.book.as_deref()
    }

    pub fn fields(&self) -> &[(Label, Field)] {
        &self.fields
    }

    pub fn stored(&self) -> bool {
        self.stored
    }

    pub(crate) fn weight(&self) -> usize {
        self.fields.iter().fold(160, |all, (_, field)| {
            all + 32
                + match field {
                    Field::Content(content) => content.as_str().len(),
                    Field::Name(name) => name.as_str().len(),
                    Field::Stack(stack) => stack.frames().iter().map(|frame| frame.as_str().len()).sum(),
                    Field::Label(_) | Field::Number(_) | Field::Flag(_) | Field::Id(_) => 0,
                }
        })
    }
}
