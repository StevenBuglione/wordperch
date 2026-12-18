//! The shared types of AI tasks and conversations (Kotlin `shared/core` `AiTasks.kt` and `AiThreads.kt`), read from
//! the JSON Kotlin stores and written in either of its encodings ([`super::wire`]).
//!
//! Reading follows the stored columns' `Json { ignoreUnknownKeys = true }`: unknown keys are skipped, a missing field
//! takes its default, and a value of the wrong kind is an error.

use serde::Deserialize;
use serde_json::Value;

use super::wire::{Mode, Obj, Wire, strings};

/// An enum written as its `@SerialName`.
macro_rules! wire_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            /// Its `@SerialName`, which is also the database's `wire()` name.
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
    /// `AiTaskKind`.
    TaskKind {
        Ask => "ask", Explain => "explain", Recap => "recap", Quiz => "quiz", Compare => "compare", Word => "word",
        Describe => "describe", Talk => "talk", PrepareBooks => "prepare_books", HomeEdition => "home_edition",
        StudyPrompt => "study_prompt", Preview => "preview", Other => "other",
    }
);

wire_enum!(
    /// `AiTaskStatus`.
    Status { Queued => "queued", Running => "running", Done => "done", Stopped => "stopped", Failed => "failed", Refused => "refused" }
);

impl Status {
    /// Neither queued nor running.
    pub const fn ended(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

wire_enum!(
    /// `AiTaskOrigin`.
    Origin { Reader => "reader", Background => "background", Preview => "preview" }
);

wire_enum!(
    /// `AiStepKind`.
    StepKind {
        Waiting => "waiting", Finding => "finding", Reading => "reading", CheckingNotes => "checking_notes",
        Sending => "sending", Writing => "writing", Listening => "listening", Speaking => "speaking",
        Saving => "saving", Other => "other",
    }
);

wire_enum!(
    /// `AiRole`.
    Role { Reader => "reader", Assistant => "assistant" }
);

wire_enum!(
    /// `AiReasoningState`.
    ReasoningState { Streaming => "streaming", Done => "done" }
);

wire_enum!(
    /// `AiReasoningSource`.
    ReasoningSource { Raw => "raw", Summary => "summary" }
);

wire_enum!(
    /// `AiToolState`.
    ToolState { Running => "running", Done => "done", Failed => "failed", Refused => "refused" }
);

#[allow(clippy::derivable_impls, reason = "the macro makes the enum")]
impl Default for ReasoningState {
    fn default() -> Self {
        Self::Done
    }
}

#[allow(clippy::derivable_impls, reason = "the macro makes the enum")]
impl Default for ReasoningSource {
    fn default() -> Self {
        Self::Raw
    }
}

#[allow(clippy::derivable_impls, reason = "the macro makes the enum")]
impl Default for ToolState {
    fn default() -> Self {
        Self::Running
    }
}

/// `AiTaskProvider`: who answers a task.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProvider {
    pub id: String,
    pub label: String,
    pub monogram: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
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

/// `AiQueue`: why a task waits.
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

/// `AiSent`: what a request sent, and where.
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

/// `AiTaskError`.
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

/// `AiRefusal`.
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

/// `AiStep`: one thing a task did.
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

/// `AiTask`: one piece of AI work, running or recent.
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
    /// Queued or running.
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

/// `AiTasks`: a reader's running and recent tasks.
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

/// `AdminAiTasks`: background work, and how many readers' tasks run.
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

/// `AiModelChoice`: an account, and the model picked on it.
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

/// `AiThread`: a saved conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    pub choice: Option<ModelChoice>,
    pub created_at: i64,
    pub updated_at: i64,
    pub preview: Option<String>,
    pub live_task: Option<String>,
    pub messages: i32,
}

impl Wire for Thread {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("title", self.title.as_str())
            .put("mode", self.mode.as_str())
            .opt("book", self.book.as_deref())
            .opt("bookTitle", self.book_title.as_deref())
            .def("pinned", self.pinned, !self.pinned)
            .def("archived", self.archived, !self.archived)
            .nested("choice", self.choice.as_ref(), mode)
            .put("createdAt", self.created_at)
            .put("updatedAt", self.updated_at)
            .opt("preview", self.preview.as_deref())
            .opt("liveTask", self.live_task.as_deref())
            .def("messages", self.messages, self.messages == 0)
            .done()
    }
}

/// `AiScope`: how far an answer read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    #[serde(default)]
    pub up_to_chapter: Option<i32>,
}

impl Wire for Scope {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode).opt("upToChapter", self.up_to_chapter).done()
    }
}

/// `AiContext`: what the reader attached to a question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Context {
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(default)]
    pub up_to_chapter: Option<i32>,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub locator: Option<String>,
}

impl Wire for Context {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("kind", self.kind.as_str())
            .put("label", self.label.as_str())
            .opt("book", self.book.as_deref())
            .opt("upToChapter", self.up_to_chapter)
            .opt("quote", self.quote.as_deref())
            .opt("locator", self.locator.as_deref())
            .done()
    }
}

/// `AiAction`: a change the answer proposes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub id: String,
    pub contract: String,
    pub title: String,
    pub preview: String,
    pub confirm_label: String,
    #[serde(default = "proposed")]
    pub state: String,
    #[serde(default)]
    pub undo_until: Option<i64>,
    #[serde(default)]
    pub result: Option<String>,
}

fn proposed() -> String {
    "proposed".into()
}

impl Wire for Action {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("contract", self.contract.as_str())
            .put("title", self.title.as_str())
            .put("preview", self.preview.as_str())
            .put("confirmLabel", self.confirm_label.as_str())
            .def("state", self.state.as_str(), self.state == "proposed")
            .opt("undoUntil", self.undo_until)
            .opt("result", self.result.as_deref())
            .done()
    }
}

/// `AiPart.ToolCall`: a tool the model used. On its own (a `tool` event's `call`) it carries no `type`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    pub call_id: String,
    pub tool: String,
    pub label: String,
    #[serde(default)]
    pub input: String,
    #[serde(default)]
    pub state: ToolState,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub count: Option<i32>,
    #[serde(default)]
    pub chars: Option<i32>,
    #[serde(default)]
    pub seconds: Option<i32>,
}

impl ToolCall {
    fn fields(&self, object: Obj) -> Obj {
        object
            .put("callId", self.call_id.as_str())
            .put("tool", self.tool.as_str())
            .put("label", self.label.as_str())
            .def("input", self.input.as_str(), self.input.is_empty())
            .def("state", self.state, self.state == ToolState::Running)
            .opt("result", self.result.as_deref())
            .opt("count", self.count)
            .opt("chars", self.chars)
            .opt("seconds", self.seconds)
    }
}

impl Wire for ToolCall {
    fn wire(&self, mode: Mode) -> Value {
        self.fields(Obj::new(mode)).done()
    }
}

/// `AiPart`: one piece of a message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Part {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "citation")]
    Citation {
        label: String,
        #[serde(default)]
        chapter: Option<i32>,
        #[serde(default)]
        quote: Option<String>,
        #[serde(default)]
        href: Option<String>,
        #[serde(default)]
        start: Option<i32>,
        #[serde(default)]
        end: Option<i32>,
        #[serde(default)]
        n: Option<i32>,
    },
    #[serde(rename = "openui")]
    OpenUi {
        program: String,
        #[serde(default)]
        components: Vec<String>,
    },
    #[serde(rename = "action")]
    Action { action: Action },
    #[serde(rename = "followups")]
    FollowUps { items: Vec<String> },
    #[serde(rename = "card")]
    Card { kind: String, data: Value },
    #[serde(rename = "problem")]
    Problem {
        code: String,
        message: String,
        #[serde(default)]
        retryable: bool,
    },
    #[serde(rename = "reasoning")]
    Reasoning {
        text: String,
        #[serde(default)]
        seconds: Option<i32>,
        #[serde(default)]
        state: ReasoningState,
        #[serde(default)]
        source: ReasoningSource,
        #[serde(default)]
        started_at: Option<i64>,
    },
    #[serde(rename = "tool_call")]
    ToolCall(ToolCall),
}

impl Part {
    /// What `ai_message.text` keeps of this part, for search.
    pub fn searchable(&self) -> String {
        match self {
            Self::Text { text } => text.clone(),
            Self::Citation { quote, label, .. } => quote.clone().unwrap_or_else(|| label.clone()),
            Self::Problem { message, .. } => message.clone(),
            Self::FollowUps { items } => items.join("\n"),
            _ => String::new(),
        }
    }
}

impl Wire for Part {
    fn wire(&self, mode: Mode) -> Value {
        match self {
            Self::Text { text } => Obj::typed(mode, "text").put("text", text.as_str()).done(),
            Self::Citation {
                label,
                chapter,
                quote,
                href,
                start,
                end,
                n,
            } => Obj::typed(mode, "citation")
                .put("label", label.as_str())
                .opt("chapter", *chapter)
                .opt("quote", quote.as_deref())
                .opt("href", href.as_deref())
                .opt("start", *start)
                .opt("end", *end)
                .opt("n", *n)
                .done(),
            Self::OpenUi { program, components } => Obj::typed(mode, "openui")
                .put("program", program.as_str())
                .def("components", strings(components), components.is_empty())
                .done(),
            Self::Action { action } => Obj::typed(mode, "action").with("action", action, mode).done(),
            Self::FollowUps { items } => Obj::typed(mode, "followups").put("items", strings(items)).done(),
            Self::Card { kind, data } => Obj::typed(mode, "card")
                .put("kind", kind.as_str())
                .put("data", data.clone())
                .done(),
            Self::Problem {
                code,
                message,
                retryable,
            } => Obj::typed(mode, "problem")
                .put("code", code.as_str())
                .put("message", message.as_str())
                .def("retryable", *retryable, !retryable)
                .done(),
            Self::Reasoning {
                text,
                seconds,
                state,
                source,
                started_at,
            } => Obj::typed(mode, "reasoning")
                .put("text", text.as_str())
                .opt("seconds", *seconds)
                .def("state", *state, *state == ReasoningState::Done)
                .def("source", *source, *source == ReasoningSource::Raw)
                .opt("startedAt", *started_at)
                .done(),
            Self::ToolCall(call) => call.fields(Obj::typed(mode, "tool_call")).done(),
        }
    }
}

/// `AiMessage`: one turn of a conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: String,
    pub thread: String,
    pub role: Role,
    pub parts: Vec<Part>,
    pub context: Vec<Context>,
    pub task: Option<String>,
    pub provider: Option<TaskProvider>,
    pub sent: Option<Sent>,
    pub elapsed_ms: Option<i64>,
    pub scope: Option<Scope>,
    pub created_at: i64,
}

impl Wire for Message {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("thread", self.thread.as_str())
            .put("role", self.role)
            .list("parts", &self.parts, mode)
            .list("context", &self.context, mode)
            .opt("task", self.task.as_deref())
            .nested("provider", self.provider.as_ref(), mode)
            .nested("sent", self.sent.as_ref(), mode)
            .opt("elapsedMs", self.elapsed_ms)
            .nested("scope", self.scope.as_ref(), mode)
            .put("createdAt", self.created_at)
            .done()
    }
}

/// `AiThreads`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Threads {
    pub threads: Vec<Thread>,
}

impl Wire for Threads {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode).list("threads", &self.threads, mode).done()
    }
}

/// `AiThreadPage`: a conversation and its messages.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadPage {
    pub thread: Thread,
    pub messages: Vec<Message>,
}

impl Wire for ThreadPage {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .with("thread", &self.thread, mode)
            .put("messages", self.messages.wire(mode))
            .done()
    }
}

/// `AiSendResult`: the reader's saved message, its thread, and the task that answers it.
#[derive(Debug, Clone, PartialEq)]
pub struct SendResult {
    pub message: Message,
    pub thread: Thread,
    pub task: String,
}

impl Wire for SendResult {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .with("message", &self.message, mode)
            .with("thread", &self.thread, mode)
            .put("task", self.task.as_str())
            .done()
    }
}

/// `AiTaskEvent`: one line of the task stream.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Snapshot(Vec<Task>),
    Changed(Box<Task>),
    Step {
        id: String,
        step: Step,
    },
    Text {
        id: String,
        delta: String,
    },
    Reasoning {
        id: String,
        delta: String,
        source: ReasoningSource,
    },
    Tool {
        id: String,
        call: ToolCall,
    },
    Ping,
    Thread(Box<Thread>),
    Message(Box<Message>),
}

impl Wire for Event {
    fn wire(&self, mode: Mode) -> Value {
        match self {
            Self::Snapshot(tasks) => Obj::typed(mode, "snapshot").put("tasks", tasks.wire(mode)).done(),
            Self::Changed(task) => Obj::typed(mode, "task").with("task", task.as_ref(), mode).done(),
            Self::Step { id, step } => Obj::typed(mode, "step")
                .put("id", id.as_str())
                .with("step", step, mode)
                .done(),
            Self::Text { id, delta } => Obj::typed(mode, "text")
                .put("id", id.as_str())
                .put("delta", delta.as_str())
                .done(),
            Self::Reasoning { id, delta, source } => Obj::typed(mode, "reasoning")
                .put("id", id.as_str())
                .put("delta", delta.as_str())
                .def("source", *source, *source == ReasoningSource::Raw)
                .done(),
            Self::Tool { id, call } => Obj::typed(mode, "tool")
                .put("id", id.as_str())
                .with("call", call, mode)
                .done(),
            Self::Ping => Obj::typed(mode, "ping").done(),
            Self::Thread(thread) => Obj::typed(mode, "thread").with("thread", thread.as_ref(), mode).done(),
            Self::Message(message) => Obj::typed(mode, "message")
                .with("message", message.as_ref(), mode)
                .done(),
        }
    }
}
