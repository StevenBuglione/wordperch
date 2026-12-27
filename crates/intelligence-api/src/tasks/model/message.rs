use serde::Deserialize;
use serde_json::Value;

use super::thread::{Context, Scope};
use super::{ReasoningSource, ReasoningState, Role, Sent, TaskProvider, ToolCall, ToolState};
use crate::rules::conversation::{HELPER_CHANGE, PICTURE};
use crate::tasks::wire::{Mode, Obj, Wire, strings};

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

fn called(call: &ToolCall, object: Obj) -> Obj {
    object
        .put("callId", call.call_id.as_str())
        .put("tool", call.tool.as_str())
        .put("label", call.label.as_str())
        .def("input", call.input.as_str(), call.input.is_empty())
        .def("state", call.state, call.state == ToolState::Running)
        .opt("result", call.result.as_deref())
        .opt("count", call.count)
        .opt("chars", call.chars)
        .opt("seconds", call.seconds)
}

impl Wire for ToolCall {
    fn wire(&self, mode: Mode) -> Value {
        called(self, Obj::new(mode)).done()
    }
}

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
        chapter_title: Option<String>,
        #[serde(default)]
        quote: Option<String>,
        #[serde(default)]
        before: Option<String>,
        #[serde(default)]
        after: Option<String>,
        #[serde(default)]
        href: Option<String>,
        #[serde(default)]
        start: Option<i32>,
        #[serde(default)]
        end: Option<i32>,
        #[serde(default)]
        n: Option<i32>,
        #[serde(default)]
        origin: Option<String>,
        #[serde(default)]
        thread: Option<String>,
        #[serde(default)]
        message_id: Option<String>,
        #[serde(default)]
        page: Option<String>,
        #[serde(default)]
        block: Option<String>,
        #[serde(default)]
        book: Option<String>,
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
    pub fn searchable(&self) -> String {
        match self {
            Self::Text { text } => text.clone(),
            Self::Citation {
                quote,
                label,
                origin: None,
                ..
            } => quote.clone().unwrap_or_else(|| label.clone()),
            Self::Problem { message, .. } => message.clone(),
            Self::FollowUps { items } => items.join("\n"),
            Self::Card { kind, data } if [PICTURE, HELPER_CHANGE].contains(&kind.as_str()) => {
                data["plain"].as_str().unwrap_or_default().to_owned()
            }
            Self::Citation { origin: Some(_), .. }
            | Self::OpenUi { .. }
            | Self::Action { .. }
            | Self::Card { .. }
            | Self::Reasoning { .. }
            | Self::ToolCall(_) => String::new(),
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
                chapter_title,
                quote,
                before,
                after,
                href,
                start,
                end,
                n,
                origin,
                thread,
                message_id,
                page,
                block,
                book,
            } => Obj::typed(mode, "citation")
                .put("label", label.as_str())
                .opt("chapter", *chapter)
                .some("chapterTitle", chapter_title.as_deref())
                .opt("quote", quote.as_deref())
                .some("before", before.as_deref())
                .some("after", after.as_deref())
                .opt("href", href.as_deref())
                .opt("start", *start)
                .opt("end", *end)
                .opt("n", *n)
                .some("origin", origin.as_deref())
                .some("thread", thread.as_deref())
                .some("messageId", message_id.as_deref())
                .some("page", page.as_deref())
                .some("block", block.as_deref())
                .some("book", book.as_deref())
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
            Self::ToolCall(call) => called(call, Obj::typed(mode, "tool_call")).done(),
        }
    }
}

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
