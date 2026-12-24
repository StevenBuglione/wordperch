use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::FeedbackItem;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminOverview {
    pub version: String,
    pub uptime_seconds: i64,
    pub kavita_origin: Option<String>,
    #[wire(
        description = "How many books the server's libraries hold, without those turned off. Null before a first sync ends"
    )]
    pub books: Option<i64>,
    pub readers: i64,
    pub devices: i64,
    pub plugins: i64,
    pub plugins_waiting: i64,
    pub sign_in_covers: i64,
    pub health: ServerHealth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackChange {
    pub state: FeedbackChangeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackChangeState {
    #[serde(rename = "new")]
    New,
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "done")]
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackList {
    pub items: Vec<FeedbackItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackReply {
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to_chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerHealth {
    pub cpu_percent: Option<i64>,
    pub memory_percent: Option<i64>,
    pub disk_percent: Option<i64>,
    pub disk_used_bytes: Option<i64>,
    pub disk_total_bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerJob {
    pub id: String,
    #[wire(description = "catalog_sync, pdf_pages or backup; more kinds may follow")]
    pub kind: String,
    #[wire(description = "What the job does, without naming a reader")]
    pub title: String,
    #[wire(description = "The reader it works for, for the owner only")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reader: Option<String>,
    pub state: ServerJobState,
    #[wire(minimum = 0)]
    pub done: i64,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub total: Option<i64>,
    #[wire(description = "Seconds left at the current run's pace")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub eta_seconds: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub failure: Option<String>,
    #[wire(description = "What to do about the failure")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub advice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub actions: Option<Vec<ServerJobActionsItem>>,
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub started_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerJobActionsItem {
    #[serde(rename = "pause")]
    Pause,
    #[serde(rename = "resume")]
    Resume,
    #[serde(rename = "cancel")]
    Cancel,
    #[serde(rename = "up")]
    Up,
    #[serde(rename = "down")]
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerJobState {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "paused")]
    Paused,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerJobs {
    pub jobs: Vec<ServerJob>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub sign_in_covers: Option<bool>,
    #[wire(description = "What every device calls this server. Left out of a change, it stays as it is.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 60, default = r#""Home Library""#)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": "integer", "enum": [1, 2, 5, 10, 20, 50, 100], "default": 5, "description": "The most the server keeps of prepared books for reading while the library is down, in GB. Least recently read books go first, never one a reader is in the middle of."}"#
    )]
    pub offline_cache_gb: Option<i64>,
    #[wire(description = "Bytes of prepared books kept now.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, read_only)]
    pub offline_cache_used: Option<i64>,
    #[wire(
        description = "Readers may lend books to each other (#100). Turning it off ends every loan; borrowers keep their own notes and places."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub lending: Option<bool>,
    #[wire(
        description = "Readers may connect their own Claude plan (#155). Off until the owner turns it on, after reviewing the open questions, Anthropic's terms for their own use among them. Off hides Claude from every reader and stops its tasks; readers' sign-ins stay until they sign out."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub claude_readers: Option<bool>,
    #[wire(
        description = "Whether this server can run Claude for readers at all: its agent runtime and Claude's image (#175)."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, read_only, default = "false")]
    pub claude_offered: Option<bool>,
    #[wire(
        description = "The operator's own ChatGPT plan through Codex (#170). Turning it on needs the owner's reader session in the same browser: that reader becomes the only one who may use it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub codex_operator: Option<bool>,
    #[wire(description = "The reader who operates the server, while ChatGPT through Codex is on.")]
    #[serde(default)]
    #[wire(optional, nullable, read_only)]
    pub codex_operator_name: Option<String>,
    #[wire(description = "Whether this server lists ChatGPT through Codex at all.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, read_only)]
    pub codex_offered: Option<bool>,
    #[wire(
        description = "Whether readers may connect OpenCode (#207), which runs their requests in the agent runtime with a service they connect; their own OpenRouter key is the first. Off on a fresh server; it applies at once, with no restart. A change while the server's environment lists OpenRouter is reader_keys_fixed (409). In a change, each value left out stays as it is."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reader_open_code: Option<ServerSettingsReaderOpenCode>,
    #[wire(
        description = "The operator's ChatGPT voice through Codex (#170). Needs codexOperator on; turning codexOperator off turns this off too. Only the operator may talk with it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub codex_voice: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(inline)]
pub struct ServerSettingsReaderOpenCode {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub on: Option<bool>,
    #[wire(
        description = "The free model readers' OpenRouter keys use while Free models only is on, unless a reader chooses another. Its name ends in :free."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""meta/muse-ember-1.1:free""#)]
    pub free_model: Option<String>,
    #[wire(description = "The server's environment lists OpenRouter, so it decides; Admin only shows it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, read_only)]
    pub fixed: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SettingInfo {
    pub spec: SettingSpec,
    pub is_set: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub r#type: Option<SettingType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub help: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
pub enum SettingType {
    #[serde(rename = "TEXT")]
    Text,
    #[serde(rename = "SECRET")]
    Secret,
    #[serde(rename = "BOOLEAN")]
    Boolean,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SettingsChange {
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SetupChange {
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"enum": ["library", "preview", "ai", "invite", "read", null]}"#
    )]
    pub step: Option<serde_json::Value>,
    #[wire(schema = r#"{"enum": ["skip", "done", "resume", "dismiss"]}"#)]
    pub action: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "What the key could see when the library was connected: library names, the number of books and a few titles."
)]
pub struct SetupFound {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub libraries: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub titles: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SetupProgress {
    pub steps: Vec<SetupStep>,
    #[wire(description = "The first step neither done nor skipped.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<String>,
    #[wire(
        optional,
        description = "Connecting an AI, which is optional and never holds up the other steps.",
        schema = r#"{"enum": ["done", "skipped", "todo"]}"#
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<serde_json::Value>,
    #[wire(
        optional,
        description = "The server's encryption key: ready, unavailable because it can't be saved or read, or lost while saved sign-ins still need it.",
        schema = r#"{"enum": ["ready", "unavailable", "lost"]}"#
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub found: Option<SetupFound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub readers: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub invitations: Option<i64>,
    #[wire(description = "The owner said setup is finished.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub dismissed: Option<bool>,
    #[wire(description = "Every step is done.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SetupStep {
    #[wire(schema = r#"{"enum": ["owner", "library", "preview", "invite", "read"]}"#)]
    pub id: serde_json::Value,
    #[wire(schema = r#"{"enum": ["done", "skipped", "todo"]}"#)]
    pub state: serde_json::Value,
}
