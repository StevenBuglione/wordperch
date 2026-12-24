use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub target: AutomationTarget2,
    #[wire(max_length = 60)]
    pub label: String,
    pub events: Vec<AutomationEventsItem>,
    pub paused: bool,
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub url: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub folder: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub plugin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hook: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last: Option<AutomationResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub waiting: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub paused: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 60)]
    pub label: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub events: Option<Vec<AutomationChangeEventsItem>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationChangeEventsItem {
    #[serde(rename = "book.finished")]
    BookFinished,
    #[serde(rename = "chapter.completed")]
    ChapterCompleted,
    #[serde(rename = "highlight.created")]
    HighlightCreated,
    #[serde(rename = "note.created")]
    NoteCreated,
    #[serde(rename = "quiz.completed")]
    QuizCompleted,
    #[serde(rename = "book.added")]
    BookAdded,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationCreated {
    pub automation: Automation,
    #[wire(description = "A webhook's signing secret, shown once.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub secret: Option<String>,
}

impl std::fmt::Debug for AutomationCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutomationCreated").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationDeliveries {
    pub deliveries: Vec<AutomationDelivery>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationDelivery {
    pub event: String,
    pub kind: String,
    pub book_id: String,
    pub happened_at: i64,
    pub state: AutomationDeliveryState,
    pub attempts: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub detail: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub finished_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationDeliveryState {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "delivered")]
    Delivered,
    #[serde(rename = "skipped")]
    Skipped,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationEventsItem {
    #[serde(rename = "book.finished")]
    BookFinished,
    #[serde(rename = "chapter.completed")]
    ChapterCompleted,
    #[serde(rename = "highlight.created")]
    HighlightCreated,
    #[serde(rename = "note.created")]
    NoteCreated,
    #[serde(rename = "quiz.completed")]
    QuizCompleted,
    #[serde(rename = "book.added")]
    BookAdded,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationInput {
    pub target: AutomationInputTarget,
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    pub events: Vec<AutomationInputEventsItem>,
    #[wire(description = "A webhook's https address.")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 1000)]
    pub url: Option<String>,
    #[wire(description = "A Markdown export's folder.")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 60)]
    pub folder: Option<String>,
    #[wire(description = "A Readwise access token, written once.")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 400)]
    pub token: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub plugin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hook: Option<String>,
}

impl std::fmt::Debug for AutomationInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutomationInput").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationInputEventsItem {
    #[serde(rename = "book.finished")]
    BookFinished,
    #[serde(rename = "chapter.completed")]
    ChapterCompleted,
    #[serde(rename = "highlight.created")]
    HighlightCreated,
    #[serde(rename = "note.created")]
    NoteCreated,
    #[serde(rename = "quiz.completed")]
    QuizCompleted,
    #[serde(rename = "book.added")]
    BookAdded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationInputTarget {
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "webhook")]
    Webhook,
    #[serde(rename = "readwise")]
    Readwise,
    #[serde(rename = "hook")]
    Hook,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationList {
    pub automations: Vec<Automation>,
    pub targets: Vec<AutomationTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationResult {
    pub state: AutomationResultState,
    pub at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationResultState {
    #[serde(rename = "delivered")]
    Delivered,
    #[serde(rename = "skipped")]
    Skipped,
    #[serde(rename = "retrying")]
    Retrying,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationTarget {
    pub target: String,
    pub label: String,
    pub events: Vec<AutomationTargetEventsItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub available: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub plugin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hook: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationTarget2 {
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "webhook")]
    Webhook,
    #[serde(rename = "readwise")]
    Readwise,
    #[serde(rename = "hook")]
    Hook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationTargetEventsItem {
    #[serde(rename = "book.finished")]
    BookFinished,
    #[serde(rename = "chapter.completed")]
    ChapterCompleted,
    #[serde(rename = "highlight.created")]
    HighlightCreated,
    #[serde(rename = "note.created")]
    NoteCreated,
    #[serde(rename = "quiz.completed")]
    QuizCompleted,
    #[serde(rename = "book.added")]
    BookAdded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationTestResult {
    pub state: AutomationTestResultState,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AutomationTestResultState {
    #[serde(rename = "delivered")]
    Delivered,
    #[serde(rename = "skipped")]
    Skipped,
    #[serde(rename = "retrying")]
    Retrying,
    #[serde(rename = "failed")]
    Failed,
}
