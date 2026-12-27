use serde::{Deserialize, Serialize};

use crate::types::{AiModelChoice, AiTaskProvider};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "A proposed change on a #202 action contract; nothing runs until the reader confirms.")]
pub struct AiAction {
    pub id: String,
    pub contract: String,
    pub title: String,
    pub preview: String,
    pub confirm_label: String,
    #[wire(description = "proposed, confirmed, running, done, cancelled, failed or undone.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""proposed""#)]
    pub state: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub undo_until: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What a reader attached to a question, drawn as a chip.")]
pub struct AiContext {
    #[wire(description = "book, selection, chapter or note.")]
    pub kind: String,
    pub label: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to_chapter: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub quote: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiMessage {
    pub id: String,
    pub thread: String,
    pub role: AiMessageRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub parts: Option<Vec<AiPart>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub context: Option<Vec<AiContext>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub task: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub provider: Option<AiTaskProvider>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sent: Option<AiSent>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub elapsed_ms: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub scope: Option<AiScope>,
    #[wire(format = "int64")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiMessageRole {
    #[serde(rename = "reader")]
    Reader,
    #[serde(rename = "assistant")]
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "One part of a message, told apart by type: text (text), citation (label, chapter, chapterTitle, quote, href, start, end, n; one from another of the reader's chats has origin, thread and messageId in place of href, start and end), openui (program, components), action (action), followups (items), card (kind, data: a feature's whole answer), problem (code, message, retryable), reasoning (text, seconds, state, source, startedAt: one stretch of the model's thinking, only as its provider returned it; the first has the seconds of all of it) or tool_call (callId, tool, label, input, state, result, count, chars, seconds). In a message: reasoning and tool calls in the order they happened, then text, citations, cards, problem."
)]
pub struct AiPart {
    pub r#type: AiPartType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub seconds: Option<i64>,
    #[wire(description = "reasoning: streaming or done. tool_call: running, done, failed or refused.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub state: Option<AiPartState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<AiPartSource>,
    #[wire(description = "Epoch milliseconds.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable, format = "int64")]
    pub started_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tool: Option<String>,
    #[wire(description = "One short line summing up what the tool was asked.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub input: Option<String>,
    #[wire(description = "One short line summing up what it found, or why it was refused.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub chars: Option<i64>,
    #[wire(description = "A citation's marker in the answer's text, such as [2].")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub n: Option<i64>,
    #[wire(description = "The name the book gives the chapter a citation is from. Left out when it has none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter_title: Option<String>,
    #[wire(description = "The book's sentence before a citation's quote, in the same paragraph.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub before: Option<String>,
    #[wire(description = "The book's sentence after a citation's quote, in the same paragraph.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub after: Option<String>,
    #[wire(
        description = "chat for a citation of another of the reader's chats, note for one of their notes, book for a whole book of the project; left out for a place in the book."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub origin: Option<String>,
    #[wire(description = "The chat a citation links to. None once that chat is deleted.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub thread: Option<String>,
    #[wire(description = "The message in that chat.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub message_id: Option<String>,
    #[wire(description = "The page of notes a citation links to. None once it is deleted.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub page: Option<String>,
    #[wire(description = "The line on that page.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub block: Option<String>,
    #[wire(
        description = "The book a citation with the origin book links to: one of the project's that was looked in."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub program: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub components: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub action: Option<AiAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub items: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<String>,
    #[wire(description = "Any JSON: the feature's answer as its own screen reads it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub data: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub retryable: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiPartSource {
    #[serde(rename = "raw")]
    Raw,
    #[serde(rename = "summary")]
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiPartState {
    #[serde(rename = "streaming")]
    Streaming,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "refused")]
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiPartType {
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "citation")]
    Citation,
    #[serde(rename = "openui")]
    Openui,
    #[serde(rename = "action")]
    Action,
    #[serde(rename = "followups")]
    Followups,
    #[serde(rename = "card")]
    Card,
    #[serde(rename = "problem")]
    Problem,
    #[serde(rename = "reasoning")]
    Reasoning,
    #[serde(rename = "tool_call")]
    ToolCall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "A queued task's place in line.")]
pub struct AiQueue {
    pub position: i64,
    #[wire(description = "model_busy or after_task.")]
    pub reason: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub after_task: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiReadEntry {
    pub at: i64,
    pub feature: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    pub title: String,
    pub read: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiReadLog {
    pub entries: Vec<AiReadEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Why a task never ran; nothing was sent.")]
pub struct AiRefusal {
    pub reason: AiRefusalReason,
    pub code: String,
    pub message: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub used: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiRefusalReason {
    #[serde(rename = "book_private")]
    BookPrivate,
    #[serde(rename = "quota")]
    Quota,
    #[serde(rename = "consent")]
    Consent,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiScope {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to_chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSend {
    pub text: String,
    #[wire(format = "uuid")]
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub context: Option<Vec<AiContext>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<AiModelChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSendResult {
    pub message: AiMessage,
    pub thread: AiThread,
    pub task: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What a run sent, and to whom by name.")]
pub struct AiSent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub passages: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
    pub destination: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiStep {
    pub kind: AiStepKind,
    #[wire(description = "Plain words, ready to show.")]
    pub label: String,
    #[wire(description = "Epoch milliseconds.")]
    #[wire(format = "int64")]
    pub at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub ended_at: Option<i64>,
    #[wire(
        description = "Once done, what it did in the past tense, such as \"Read chapter 3\". None for a step cut short."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub done_label: Option<String>,
    #[wire(description = "How many the step handled, such as the passages sent.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub count: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiStepKind {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "finding")]
    Finding,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "checking_notes")]
    CheckingNotes,
    #[serde(rename = "sending")]
    Sending,
    #[serde(rename = "writing")]
    Writing,
    #[serde(rename = "listening")]
    Listening,
    #[serde(rename = "speaking")]
    Speaking,
    #[serde(rename = "saving")]
    Saving,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "A saved conversation (#211).")]
pub struct AiThread {
    pub id: String,
    pub title: String,
    #[wire(description = "ask, explain, words, xray, recap, study or talk.")]
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_title: Option<String>,
    #[wire(description = "The project it is in (#324). It is then not on its book's page.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub project_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub archived: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<AiModelChoice>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
    #[wire(description = "The mode and the live state or last answer, \"Ask · writing\".")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub preview: Option<String>,
    #[wire(description = "The task writing an answer now.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub live_task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub messages: Option<i64>,
    #[wire(
        description = "In a list: the chat begins past the reader's current place in its book. Its title is then a plain neutral one for older apps, and its last line is left out; write your own words instead."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub later: Option<bool>,
    #[wire(
        description = "In a search: the line of a question or an answer the words were found in, up to 200 characters. Absent when only the title matched, and for a chat marked later."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub r#match: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiThreadChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pinned: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub archived: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<AiModelChoice>,
    #[wire(
        description = "The project to move the chat into, which takes its book along; empty to move it back to its book. Only ask and explain chats can be in one."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiThreadPage {
    pub thread: AiThread,
    pub messages: Vec<AiMessage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiThreads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub threads: Option<Vec<AiThread>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NewAiThread {
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[wire(description = "The project to start it in.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub project: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<AiModelChoice>,
}
