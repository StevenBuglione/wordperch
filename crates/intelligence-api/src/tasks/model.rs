use serde::Deserialize;
use serde_json::Value;

use super::wire::{Mode, Obj, Wire};

pub mod message;
pub mod thread;

pub use message::{Action, Message, Part, ToolCall};
pub use thread::{Context, Event, Scope, SendResult, Thread, ThreadPage, Threads};

macro_rules! wire_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                Self::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("unknown {}", stringify!($name))))
            }
        }

        impl From<$name> for Value {
            fn from(value: $name) -> Self {
                Value::String(value.as_str().to_owned())
            }
        }
    };
}

wire_enum!(
    TaskKind {
        Ask => "ask", Explain => "explain", Recap => "recap", Quiz => "quiz", Compare => "compare", Word => "word",
        Describe => "describe", Talk => "talk", PrepareBooks => "prepare_books", HomeEdition => "home_edition",
        StudyPrompt => "study_prompt", Tidy => "tidy", Preview => "preview", Other => "other",
    }
);

wire_enum!(
    Status { Queued => "queued", Running => "running", Done => "done", Stopped => "stopped", Failed => "failed", Refused => "refused" }
);

impl Status {
    pub const fn ended(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

wire_enum!(
    Origin { Reader => "reader", Background => "background", Preview => "preview" }
);

wire_enum!(
    StepKind {
        Waiting => "waiting", Finding => "finding", Reading => "reading", CheckingNotes => "checking_notes",
        Sending => "sending", Writing => "writing", Listening => "listening", Speaking => "speaking",
        Saving => "saving", Other => "other",
    }
);

wire_enum!(
    Role { Reader => "reader", Assistant => "assistant" }
);

wire_enum!(
    #[derive(Default)]
    ReasoningState { Streaming => "streaming", #[default] Done => "done" }
);

wire_enum!(
    #[derive(Default)]
    ReasoningSource { #[default] Raw => "raw", Summary => "summary" }
);

wire_enum!(
    #[derive(Default)]
    ToolState { #[default] Running => "running", Done => "done", Failed => "failed", Refused => "refused" }
);

fn known_label<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let label = String::deserialize(from)?;
    Ok(if label == "ChatGPT plan with Codex" {
        "ChatGPT".to_owned()
    } else {
        label
    })
}

fn known_model<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let model = Option::<String>::deserialize(from)?;
    Ok(model.map(|model| crate::catalog::shown(&model).to_owned()))
}

fn known_carrier<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let via = Option::<String>::deserialize(from)?;
    Ok(via.filter(|via| via != "OpenCode"))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProvider {
    pub id: String,
    #[serde(deserialize_with = "known_label")]
    pub label: String,
    pub monogram: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default, deserialize_with = "known_model")]
    pub model: Option<String>,
    #[serde(default, deserialize_with = "known_carrier")]
    pub via: Option<String>,
    #[serde(default)]
    pub free: bool,
}

impl Wire for TaskProvider {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("label", self.label.as_str())
            .put("monogram", self.monogram.as_str())
            .opt("account", self.account.as_deref())
            .opt("model", self.model.as_deref())
            .opt("via", self.via.as_deref())
            .def("free", self.free, !self.free)
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub position: i32,
    pub reason: String,
    #[serde(default)]
    pub after_task: Option<String>,
}

impl Wire for Queue {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("position", self.position)
            .put("reason", self.reason.as_str())
            .opt("afterTask", self.after_task.as_deref())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    #[serde(default)]
    pub passages: i32,
    #[serde(default)]
    pub notes: i32,
    pub destination: String,
}

impl Wire for Sent {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .def("passages", self.passages, self.passages == 0)
            .def("notes", self.notes, self.notes == 0)
            .put("destination", self.destination.as_str())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskError {
    pub code: String,
    pub message: String,
}

impl Wire for TaskError {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("code", self.code.as_str())
            .put("message", self.message.as_str())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub reason: String,
    pub code: String,
    pub message: String,
    pub book: Option<String>,
    pub used: Option<i32>,
    pub limit: Option<i32>,
}

impl Wire for Refusal {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("reason", self.reason.as_str())
            .put("code", self.code.as_str())
            .put("message", self.message.as_str())
            .opt("book", self.book.as_deref())
            .opt("used", self.used)
            .opt("limit", self.limit)
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub kind: StepKind,
    pub label: String,
    pub at: i64,
    #[serde(default)]
    pub ended_at: Option<i64>,
    #[serde(default)]
    pub done_label: Option<String>,
    #[serde(default)]
    pub count: Option<i32>,
}

impl Wire for Step {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("kind", self.kind)
            .put("label", self.label.as_str())
            .put("at", self.at)
            .opt("endedAt", self.ended_at)
            .opt("doneLabel", self.done_label.as_deref())
            .opt("count", self.count)
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub kind: TaskKind,
    pub status: Status,
    pub origin: Origin,
    pub title: String,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub thread: Option<String>,
    pub message: Option<String>,
    pub provider: Option<TaskProvider>,
    pub steps: Vec<Step>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub problem: Option<String>,
    pub error: Option<TaskError>,
    pub refusal: Option<Refusal>,
    pub stopped_by: Option<String>,
    pub cancellable: bool,
    pub mode: Option<String>,
    pub queue: Option<Queue>,
    pub sent: Option<Sent>,
    pub retryable: bool,
    pub summary: Option<String>,
}

impl Task {
    pub const fn running(&self) -> bool {
        !self.status.ended()
    }
}

impl Wire for Task {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("kind", self.kind)
            .put("status", self.status)
            .def("origin", self.origin, self.origin == Origin::Reader)
            .put("title", self.title.as_str())
            .opt("book", self.book.as_deref())
            .opt("bookTitle", self.book_title.as_deref())
            .opt("thread", self.thread.as_deref())
            .opt("message", self.message.as_deref())
            .nested("provider", self.provider.as_ref(), mode)
            .list("steps", &self.steps, mode)
            .put("startedAt", self.started_at)
            .opt("finishedAt", self.finished_at)
            .opt("problem", self.problem.as_deref())
            .nested("error", self.error.as_ref(), mode)
            .nested("refusal", self.refusal.as_ref(), mode)
            .opt("stoppedBy", self.stopped_by.as_deref())
            .def("cancellable", self.cancellable, !self.cancellable)
            .opt("mode", self.mode.as_deref())
            .nested("queue", self.queue.as_ref(), mode)
            .nested("sent", self.sent.as_ref(), mode)
            .def("retryable", self.retryable, !self.retryable)
            .opt("summary", self.summary.as_deref())
            .done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tasks {
    pub running: Vec<Task>,
    pub recent: Vec<Task>,
}

impl Wire for Tasks {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .list("running", &self.running, mode)
            .list("recent", &self.recent, mode)
            .done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminTasks {
    pub running: Vec<Task>,
    pub recent: Vec<Task>,
    pub readers_running: i32,
}

impl Wire for AdminTasks {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .list("running", &self.running, mode)
            .list("recent", &self.recent, mode)
            .def("readersRunning", self.readers_running, self.readers_running == 0)
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelChoice {
    pub account: String,
    #[serde(default)]
    pub model: Option<String>,
}

impl ModelChoice {
    pub fn account(account: impl Into<String>) -> Self {
        Self {
            account: account.into(),
            model: None,
        }
    }
}

impl Wire for ModelChoice {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("account", self.account.as_str())
            .opt("model", self.model.as_deref())
            .done()
    }
}

#[cfg(test)]
mod tests;
