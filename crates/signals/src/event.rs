use std::panic::Location;
use std::time::Duration;

use crate::hub::Development;
use crate::record::{Record, Reporter, Severity};
use crate::trace::Trace;
use crate::word::{Id, Label, Name};

pub const SLOW: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Stopped,
    Refused,
    Blank,
    TooManySteps,
    TooMuchText,
    OutOfTime,
    Failed,
}

impl Outcome {
    pub const fn label(self) -> Label {
        Label::new(match self {
            Self::Done => "done",
            Self::Stopped => "stopped",
            Self::Refused => "refused",
            Self::Blank => "blank",
            Self::TooManySteps => "too_many_steps",
            Self::TooMuchText => "too_much_text",
            Self::OutOfTime => "out_of_time",
            Self::Failed => "failed",
        })
    }

    pub(crate) const fn severity(self) -> Severity {
        match self {
            Self::Done | Self::Stopped => Severity::Info,
            Self::Refused | Self::Blank | Self::TooManySteps | Self::TooMuchText | Self::OutOfTime => Severity::Warn,
            Self::Failed => Severity::Error,
        }
    }

    pub const fn from_ok(ok: bool) -> Self {
        if ok { Self::Done } else { Self::Failed }
    }
}

fn kept(outcome: Outcome, took: Duration) -> bool {
    let detail = || crate::current().is_some_and(|trace| trace.development().is_some());
    outcome == Outcome::Failed || took >= SLOW || detail()
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub trace: &'a Trace,
    pub method: Label,
    pub route: Label,
    pub status: u16,
    pub took: Duration,
}

impl Request<'_> {
    fn filled(&self, record: Record) -> Record {
        let (statements, database) = self.trace.database();
        record
            .of(self.trace)
            .with("http.request.method", self.method)
            .with("http.route", self.route)
            .with("http.response.status_code", self.status)
            .with("wordperch.database.statements", statements)
            .with("wordperch.database.ms", database)
            .severity(match self.status {
                500.. => Severity::Error,
                400..=499 => Severity::Warn,
                _ => Severity::Info,
            })
            .span(self.took)
    }

    pub fn troubled(&self) -> bool {
        self.status >= 500 || self.took >= SLOW
    }
}

impl From<Request<'_>> for Record {
    fn from(event: Request<'_>) -> Self {
        let mut record = event.filled(Record::everyday("request"));
        record.stored = event.troubled();
        record
    }
}

#[derive(Debug)]
pub struct Seen<'a> {
    pub request: Request<'a>,
    pub development: &'a Development,
    pub path: &'a str,
    pub searched: Option<&'a str>,
}

impl From<Seen<'_>> for Record {
    fn from(event: Seen<'_>) -> Self {
        let record = Record::development(event.development, "request");
        event
            .request
            .filled(record)
            .content(event.development, "url.path", event.path)
            .content(
                event.development,
                "wordperch.search",
                event.searched.unwrap_or_default(),
            )
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub job: Label,
    pub outcome: Outcome,
    pub reason: Option<Label>,
    pub took: Duration,
}

impl From<Job> for Record {
    fn from(event: Job) -> Self {
        crate::metric::observe("wordperch.job.duration", event.job, event.outcome, event.took);
        let mut record = Record::everyday("job")
            .with("wordperch.job", event.job)
            .with("wordperch.outcome", event.outcome.label())
            .maybe("error.type", event.reason)
            .severity(event.outcome.severity())
            .span(event.took);
        record.stored = kept(event.outcome, event.took);
        record
    }
}

#[derive(Debug, Clone)]
pub struct Plugin {
    pub plugin: Name,
    pub call: Label,
    pub outcome: Outcome,
    pub took: Duration,
}

impl From<Plugin> for Record {
    fn from(event: Plugin) -> Self {
        crate::metric::observe("wordperch.plugin.duration", event.call, event.outcome, event.took);
        let mut record = Record::everyday("plugin")
            .with("wordperch.plugin", event.plugin)
            .with("wordperch.plugin.call", event.call)
            .with("wordperch.outcome", event.outcome.label())
            .severity(event.outcome.severity())
            .span(event.took);
        record.stored = kept(event.outcome, event.took);
        record
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Library {
    pub action: Label,
    pub outcome: Outcome,
    pub took: Duration,
}

impl From<Library> for Record {
    fn from(event: Library) -> Self {
        crate::metric::observe("wordperch.library.duration", event.action, event.outcome, event.took);
        let mut record = Record::everyday("library")
            .with("wordperch.library.action", event.action)
            .with("wordperch.outcome", event.outcome.label())
            .severity(event.outcome.severity())
            .span(event.took);
        record.stored = kept(event.outcome, event.took);
        record
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Database {
    pub(crate) statements: u32,
    pub(crate) writes: u32,
    pub(crate) took: Duration,
}

impl From<Database> for Record {
    fn from(event: Database) -> Self {
        let mut record = Record::everyday("database")
            .with("db.system.name", Label::new("sqlite"))
            .with("wordperch.database.statements", event.statements)
            .with("wordperch.database.writes", event.writes)
            .span(event.took);
        record.stored = false;
        record
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Logged {
    pub severity: Severity,
    pub file: &'static str,
    pub line: u32,
    pub said: Option<Label>,
    pub fault: Option<Label>,
}

impl From<Logged> for Record {
    fn from(event: Logged) -> Self {
        Record::everyday("log")
            .with("code.file.path", Label::new(event.file))
            .with("code.line.number", event.line)
            .maybe("message", event.said)
            .maybe("error.type", event.fault)
            .severity(event.severity)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Panicked {
    pub file: &'static str,
    pub line: u32,
}

impl Panicked {
    pub fn at(location: &'static Location<'static>) -> Self {
        Self {
            file: location.file(),
            line: location.line(),
        }
    }
}

impl From<Panicked> for Record {
    fn from(event: Panicked) -> Self {
        Record::everyday("panic")
            .with("code.file.path", Label::new(event.file))
            .with("code.line.number", event.line)
            .severity(Severity::Error)
    }
}

#[derive(Debug, Clone)]
pub struct Started {
    pub version: Name,
    pub took: Duration,
}

impl From<Started> for Record {
    fn from(event: Started) -> Self {
        Record::everyday("started")
            .with("service.version", event.version)
            .span(event.took)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Tool<'a> {
    pub tool: Label,
    pub outcome: Outcome,
    pub took: Duration,
    pub arguments: &'a str,
    pub result: &'a str,
}

impl Tool<'_> {
    fn filled(&self, record: Record, trace: Option<&Trace>) -> Record {
        let record = match trace {
            Some(trace) => record.of(trace),
            None => record,
        };
        record
            .with("gen_ai.operation.name", Label::new("execute_tool"))
            .with("gen_ai.tool.name", self.tool)
            .with("wordperch.outcome", self.outcome.label())
            .with(
                "wordperch.tool.bytes",
                u32::try_from(self.result.len()).unwrap_or(u32::MAX),
            )
            .severity(self.outcome.severity())
            .span(self.took)
    }

    pub fn send(&self, trace: Option<&Trace>) {
        crate::metric::observe("wordperch.tool.duration", self.tool, self.outcome, self.took);
        let mut everyday = self.filled(Record::everyday("tool"), trace);
        everyday.stored = self.outcome == Outcome::Failed || self.took >= SLOW;
        crate::send(everyday);
        if let Some(development) = trace.and_then(Trace::development) {
            let record = self.filled(Record::development(development, "tool"), trace);
            let asked = if self.outcome == Outcome::Refused {
                ""
            } else {
                self.arguments
            };
            crate::send(
                record
                    .content(development, "gen_ai.tool.call.arguments", asked)
                    .content(development, "gen_ai.tool.call.result", self.result),
            );
        }
    }
}

#[derive(Debug)]
pub struct AgentTool<'a> {
    pub reader: &'a str,
    pub tool: Label,
    pub outcome: Outcome,
    pub reason: Option<Label>,
    pub took: Duration,
}

pub const AGENT: &str = "agent";

impl From<AgentTool<'_>> for Record {
    fn from(event: AgentTool<'_>) -> Self {
        crate::metric::observe("wordperch.tool.duration", event.tool, event.outcome, event.took);
        let mut record = Record::everyday("agent_tool")
            .with("gen_ai.operation.name", Label::new("execute_tool"))
            .with("gen_ai.tool.name", event.tool)
            .with("wordperch.outcome", event.outcome.label())
            .maybe("error.type", event.reason)
            .severity(if event.outcome == Outcome::Refused {
                Severity::Info
            } else {
                event.outcome.severity()
            })
            .span(event.took);
        record.stored =
            event.outcome != Outcome::Done || event.took >= SLOW || crate::development(event.reader).is_some();
        record.reporter = Some(Reporter {
            reader: event.reader.into(),
            device: AGENT.into(),
        });
        record
    }
}

#[derive(Debug)]
pub struct Failed;

impl Failed {
    pub fn of(development: &Development, what: &'static str, text: &str) -> Record {
        Record::development(development, "error")
            .with("wordperch.failed", Label::new(what))
            .content(development, "exception.message", text)
            .severity(Severity::Error)
    }
}

#[derive(Debug)]
pub struct Told<'a> {
    pub development: &'a Development,
    pub severity: Severity,
    pub file: &'static str,
    pub line: u32,
    pub text: &'a str,
}

impl From<Told<'_>> for Record {
    fn from(event: Told<'_>) -> Self {
        Record::development(event.development, "log")
            .with("code.file.path", Label::new(event.file))
            .with("code.line.number", event.line)
            .content(event.development, "message", event.text)
            .severity(event.severity)
    }
}

#[derive(Debug)]
pub struct Spoken<'a> {
    pub development: &'a Development,
    pub thread: Option<&'a str>,
    pub who: Label,
    pub text: &'a str,
}

impl From<Spoken<'_>> for Record {
    fn from(event: Spoken<'_>) -> Self {
        let mut record = Record::development(event.development, "spoken")
            .with("wordperch.speaker", event.who)
            .content(event.development, "message", event.text);
        record.thread = event.thread.map(Into::into);
        record
    }
}

#[derive(Debug)]
pub struct Thought<'a> {
    pub development: &'a Development,
    pub thread: Option<&'a str>,
    pub text: &'a str,
}

impl From<Thought<'_>> for Record {
    fn from(event: Thought<'_>) -> Self {
        let mut record =
            Record::development(event.development, "thinking").content(event.development, "message", event.text);
        record.thread = event.thread.map(Into::into);
        record
    }
}

pub fn book(development: &Development, book: Option<&str>) -> Option<Id> {
    book.and_then(|book| Id::of(development, book))
}
