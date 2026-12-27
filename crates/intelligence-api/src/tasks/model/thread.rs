use serde::Deserialize;
use serde_json::Value;

use super::message::Message;
use super::{ModelChoice, ReasoningSource, Step, Task, ToolCall};
use crate::rules::spaces::NOTE_LABEL;
use crate::spaces::Space;
use crate::tasks::wire::{Mode, Obj, Wire};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub project: Option<String>,
    pub project_name: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    pub choice: Option<ModelChoice>,
    pub created_at: i64,
    pub updated_at: i64,
    pub preview: Option<String>,
    pub live_task: Option<String>,
    pub messages: i32,
    pub later: bool,
    pub found: Option<String>,
}

impl Wire for Thread {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("title", self.title.as_str())
            .put("mode", self.mode.as_str())
            .opt("book", self.book.as_deref())
            .opt("bookTitle", self.book_title.as_deref())
            .some("project", self.project.as_deref())
            .some("projectName", self.project_name.as_deref())
            .def("pinned", self.pinned, !self.pinned)
            .def("archived", self.archived, !self.archived)
            .nested("choice", self.choice.as_ref(), mode)
            .put("createdAt", self.created_at)
            .put("updatedAt", self.updated_at)
            .opt("preview", self.preview.as_deref())
            .opt("liveTask", self.live_task.as_deref())
            .def("messages", self.messages, self.messages == 0)
            .def("later", self.later, !self.later)
            .some("match", self.found.as_deref())
            .done()
    }
}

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

impl Context {
    pub fn notes_on(book: String) -> Self {
        Self {
            kind: "notes".to_owned(),
            label: NOTE_LABEL.to_owned(),
            book: Some(book),
            up_to_chapter: None,
            quote: None,
            locator: None,
        }
    }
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Threads {
    pub threads: Vec<Thread>,
}

impl Wire for Threads {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode).list("threads", &self.threads, mode).done()
    }
}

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
    Marked(String),
    Thread(Box<Thread>),
    Message(Box<Message>),
    Space(Space),
    Notebook {
        page: String,
        revision: i64,
        change: Option<String>,
    },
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
            Self::Marked(mark) => Obj::typed(mode, "changed").put("mark", mark.as_str()).done(),
            Self::Thread(thread) => Obj::typed(mode, "thread").with("thread", thread.as_ref(), mode).done(),
            Self::Message(message) => Obj::typed(mode, "message")
                .with("message", message.as_ref(), mode)
                .done(),
            Self::Space(Space::Book(book)) => Obj::typed(mode, "space").put("book", book.as_str()).done(),
            Self::Space(Space::Project(id)) => Obj::typed(mode, "project").put("project", id.as_str()).done(),
            Self::Notebook { page, revision, change } => Obj::typed(mode, "notebook")
                .put("page", page.as_str())
                .put("revision", *revision)
                .opt("change", change.as_deref())
                .done(),
        }
    }
}
