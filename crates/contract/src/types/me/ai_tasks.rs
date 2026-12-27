use serde::{Deserialize, Serialize};

use crate::types::{AiMessage, AiPartState, AiQueue, AiRefusal, AiSent, AiStep, AiThread};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One run that sends a reader's text, a book's text or audio to a model (#211, #212).")]
pub struct AiTask {
    pub id: String,
    pub kind: AiTaskKind,
    pub status: AiTaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""reader""#)]
    pub origin: Option<AiTaskOrigin>,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub thread: Option<String>,
    #[wire(description = "The reader's message in the thread that this run answers.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub message: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub provider: Option<AiTaskProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub steps: Option<Vec<AiStep>>,
    #[wire(format = "int64")]
    pub started_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub finished_at: Option<i64>,
    #[wire(description = "The reason code when failed or refused.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub error: Option<AiTaskError>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub refusal: Option<AiRefusal>,
    #[wire(description = "Who stopped it, when it was stopped.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub stopped_by: Option<AiTaskStoppedBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub cancellable: Option<bool>,
    #[wire(
        description = "The thread preset: ask, explain, words, xray, recap, study or talk; absent for background work."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub mode: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub queue: Option<AiQueue>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sent: Option<AiSent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub retryable: Option<bool>,
    #[wire(description = "The collapsed line once it ends, such as \"Read 6 passages\".")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Why a task failed, in plain words.")]
pub struct AiTaskError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "One line of the task stream, told apart by type: snapshot (tasks), task (task), step (id, step), text (id, delta), reasoning (id, delta, source), tool (id, call), ping, thread (thread), message (message), space (book): what a book's page shows has changed, so read it again, or changed (mark): where the reader's own changes stand, sent first and after each change made on any device."
)]
pub struct AiTaskEvent {
    pub r#type: AiTaskEventType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tasks: Option<Vec<AiTask>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub task: Option<AiTask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub step: Option<AiStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub delta: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<AiTaskEventSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub call: Option<AiToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub thread: Option<AiThread>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub message: Option<AiMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With project: the project whose page changed, or that is gone."
    )]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With notebook: the page that changed.")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With notebook: the page's new revision. Read the page again unless you have it. A deleted page is gone."
    )]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With notebook: the change that was made or undone. Absent when notes went with their book."
    )]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With changed: the server's start, the count of changes and the count of saved places, joined by hyphens. Counted for this reader alone."
    )]
    pub mark: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One look the model takes while it works. A look without a state is still going on.")]
pub struct AiToolCall {
    pub call_id: String,
    pub tool: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub state: Option<AiPartState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub chars: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub seconds: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskEventSource {
    #[serde(rename = "raw")]
    Raw,
    #[serde(rename = "summary")]
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskEventType {
    #[serde(rename = "snapshot")]
    Snapshot,
    #[serde(rename = "task")]
    Task,
    #[serde(rename = "step")]
    Step,
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "reasoning")]
    Reasoning,
    #[serde(rename = "tool")]
    Tool,
    #[serde(rename = "ping")]
    Ping,
    #[serde(rename = "changed")]
    Changed,
    #[serde(rename = "thread")]
    Thread,
    #[serde(rename = "message")]
    Message,
    #[serde(rename = "space")]
    Space,
    #[serde(rename = "notebook")]
    Notebook,
    #[serde(rename = "project")]
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskKind {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "explain")]
    Explain,
    #[serde(rename = "recap")]
    Recap,
    #[serde(rename = "quiz")]
    Quiz,
    #[serde(rename = "compare")]
    Compare,
    #[serde(rename = "word")]
    Word,
    #[serde(rename = "describe")]
    Describe,
    #[serde(rename = "talk")]
    Talk,
    #[serde(rename = "prepare_books")]
    PrepareBooks,
    #[serde(rename = "home_edition")]
    HomeEdition,
    #[serde(rename = "study_prompt")]
    StudyPrompt,
    #[serde(rename = "tidy")]
    Tidy,
    #[serde(rename = "preview")]
    Preview,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskOrigin {
    #[serde(rename = "reader")]
    Reader,
    #[serde(rename = "background")]
    Background,
    #[serde(rename = "preview")]
    Preview,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "How much of the account's plan was used when this answer ended, as its program said.")]
pub struct AiPlanUse {
    #[wire(description = "Percent of the fullest limit.", minimum = 0, maximum = 100)]
    pub used: i32,
    #[wire(description = "When that limit starts over, in seconds since 1970.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Who answers: the provider's declared branding (#202) and a plain account line.")]
pub struct AiTaskProvider {
    pub id: String,
    pub label: String,
    #[wire(description = "One or two letters core draws as the badge.")]
    pub monogram: String,
    #[wire(description = "\"your plan\", \"your account\" or \"your key\"; absent for this server's own model.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub account: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
    #[wire(description = "The program that carries the requests, such as OpenCode.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub via: Option<String>,
    #[wire(description = "A free model, shown as \"Free · OpenRouter\".")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
    #[wire(description = "Only for a program that says.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub plan: Option<AiPlanUse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskStatus {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "refused")]
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiTaskStoppedBy {
    #[serde(rename = "reader")]
    Reader,
    #[serde(rename = "owner")]
    Owner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiTasks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub running: Option<Vec<AiTask>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<AiTask>>,
}
