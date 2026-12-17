//! Wire types first used by the `me` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentActivity {
    pub tool: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    pub summary: String,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentToken {
    pub id: String,
    pub label: String,
    /// The token's last four characters
    pub hint: String,
    /// The agent may add notes and bookmarks
    pub allow_changes: bool,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    /// Every change made with this token
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub changes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<AgentActivity>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenChange {
    pub allow_changes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenCreated {
    pub token: AgentToken,
    /// Shown once; never stored or returned again
    #[wire(pattern = "^wpa_[A-Za-z0-9_-]{43}$")]
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub allow_changes: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenList {
    pub tokens: Vec<AgentToken>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiAccount {
    pub provider: String,
    pub state: AiAccountState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiAccountState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "other_account")]
    OtherAccount,
}

/// A proposed change on a #202 action contract; nothing runs until the reader confirms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiAction {
    pub id: String,
    pub contract: String,
    pub title: String,
    pub preview: String,
    pub confirm_label: String,
    /// proposed, confirmed, running, done, cancelled, failed or undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""proposed""#)]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub undo_until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiCode {
    #[wire(max_length = 2048)]
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiConnection {
    pub provider: String,
    pub label: String,
    pub domain: String,
    pub state: AiConnectionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub method: Option<AiConnectionMethod>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    /// For an api_key provider, the vault slot (kind/provider) its key is pasted into with linkCredential.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub credential: Option<String>,
    /// The reading tasks the provider declared it may run for this reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tasks: Option<Vec<String>>,
    /// Who pays, as the provider declared it for consent screens.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<String>,
    /// What the provider receives and keeps, as it declared it for consent screens.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub data_handling: Option<String>,
    /// With not_for_you: why this reader can't connect it yet, such as ChatGPT through Codex, which serves only
    /// the server's operator.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    /// The harness that runs it, such as opencode (#207): Settings lists it under that harness.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub harness: Option<String>,
    /// The provider's declared badge letters (#202), such as OR: the chat's account picker draws them (#211).
    #[serde(default)]
    #[wire(optional, nullable)]
    pub monogram: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiConnectionMethod {
    #[serde(rename = "device_code")]
    DeviceCode,
    #[serde(rename = "paste_code")]
    PasteCode,
    #[serde(rename = "api_key")]
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiConnectionState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "needs_sign_in")]
    NeedsSignIn,
    #[serde(rename = "other_account")]
    OtherAccount,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_for_you")]
    NotForYou,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiConnections {
    pub connections: Vec<AiConnection>,
    /// False on a TV, which shows Connect from your phone instead.
    pub sign_in_here: bool,
}

/// What a reader attached to a question, drawn as a chip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiContext {
    /// book, selection, chapter or note.
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub up_to_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub locator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiDisconnected {
    pub provider: String,
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiHandoff {
    pub reference: String,
    #[wire(format = "int64")]
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiHandoffRedeem {
    #[wire(max_length = 256)]
    pub reference: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub provider: Option<AiTaskProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sent: Option<AiSent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub elapsed_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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
pub struct AiModel {
    pub id: String,
    pub label: String,
    /// Why it can't be picked now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub hint: Option<String>,
    /// One line on what it's good for, from its provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub description: Option<String>,
    /// How many tokens it reads at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub context: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub vision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
    /// Per million tokens in and out, for a model the reader pays for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub price: Option<String>,
    /// How an account groups its models: free or paid on OpenRouter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModelAccount {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub monogram: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub account: Option<String>,
    pub cost_line: String,
    pub privacy_line: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub models: Option<Vec<AiModel>>,
}

/// An account, by its choice id, and one of its models.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModelChoice {
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModelFavorites {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 24)]
    pub favorites: Option<Vec<AiModelChoice>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiModels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub accounts: Option<Vec<AiModelAccount>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub defaults: Option<BTreeMap<String, AiModelChoice>>,
    /// Models the reader starred (#241), listed first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub favorites: Option<Vec<AiModelChoice>>,
    /// The models the reader's latest chats used, newest first, at most five.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<AiModelChoice>>,
}

/// One part of a message, told apart by type: text (text), citation (label, chapter, quote, href, start, end,
/// n), openui (program, components), action (action), followups (items), card (kind, data: a feature's whole
/// answer), problem (code, message, retryable), reasoning (text, seconds, state, source, startedAt: the model's
/// own, only as its provider returned it) or tool_call (callId, tool, label, input, state, result, count,
/// chars, seconds). In a message: reasoning, tool calls, text, citations, cards, problem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiPart {
    pub r#type: AiPartType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub seconds: Option<i64>,
    /// reasoning: streaming or done. tool_call: running, done, failed or refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub state: Option<AiPartState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<AiPartSource>,
    /// Epoch milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub started_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tool: Option<String>,
    /// One short line summing up what the tool was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub input: Option<String>,
    /// One short line summing up what it found, or why it was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chars: Option<i64>,
    /// A citation's marker in the answer's text, such as [2].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub n: Option<i64>,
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
    /// Any JSON: the feature's answer as its own screen reads it.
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

/// A queued task's place in line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiQueue {
    pub position: i64,
    /// model_busy or after_task.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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

/// Why a task never ran; nothing was sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiRefusal {
    pub reason: AiRefusalReason,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub used: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub choice: Option<AiModelChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSendResult {
    pub message: AiMessage,
    pub thread: AiThread,
    pub task: String,
}

/// What a run sent, and to whom by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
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
pub struct AiSignInProgress {
    pub provider: String,
    pub state: AiSignInProgressState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiSignInProgressState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSignInStarted {
    pub flow: String,
    /// The provider's own page
    pub authorize_url: String,
    pub domain: String,
    #[wire(format = "int64")]
    pub expires_at: i64,
    /// For a device-code sign-in: the code the reader enters on the provider's page.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub user_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiStep {
    pub kind: AiStepKind,
    /// Plain words, ready to show.
    pub label: String,
    /// Epoch milliseconds.
    #[wire(format = "int64")]
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub ended_at: Option<i64>,
    /// Once done, what it did in the past tense, such as "Read chapter 3". None for a step cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub done_label: Option<String>,
    /// How many the step handled, such as the passages sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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

/// One run that sends a reader's text, a book's text or audio to a model (#211, #212).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiTask {
    pub id: String,
    pub kind: AiTaskKind,
    pub status: AiTaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""reader""#)]
    pub origin: Option<AiTaskOrigin>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub thread: Option<String>,
    /// The reader's message in the thread that this run answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub provider: Option<AiTaskProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub steps: Option<Vec<AiStep>>,
    #[wire(format = "int64")]
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub finished_at: Option<i64>,
    /// The reason code when failed or refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub problem: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub error: Option<AiTaskError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub refusal: Option<AiRefusal>,
    /// Who stopped it, when it was stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub stopped_by: Option<AiTaskStoppedBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub cancellable: Option<bool>,
    /// The thread preset: ask, explain, words, xray, recap, study or talk; absent for background work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub queue: Option<AiQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sent: Option<AiSent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub retryable: Option<bool>,
    /// The collapsed line once it ends, such as "Read 6 passages".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub summary: Option<String>,
}

/// Why a task failed, in plain words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiTaskError {
    pub code: String,
    pub message: String,
}

/// One line of the task stream, told apart by type: snapshot (tasks), task (task), step (id, step), text (id,
/// delta), reasoning (id, delta, source), tool (id, call), ping, thread (thread) or message (message).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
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
    pub call: Option<AiPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub thread: Option<AiThread>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub message: Option<AiMessage>,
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
    #[serde(rename = "thread")]
    Thread,
    #[serde(rename = "message")]
    Message,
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

/// Who answers: the provider's declared branding (#202) and a plain account line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiTaskProvider {
    pub id: String,
    pub label: String,
    /// One or two letters core draws as the badge.
    pub monogram: String,
    /// "your plan", "your account" or "your key"; absent for this server's own model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub model: Option<String>,
    /// The program that carries the requests, such as OpenCode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub via: Option<String>,
    /// A free model, shown as "Free · OpenRouter".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub free: Option<bool>,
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

/// A saved conversation (#211).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiThread {
    pub id: String,
    pub title: String,
    /// ask, explain, words, xray, recap, study or talk.
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub choice: Option<AiModelChoice>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
    /// The mode and the live state or last answer, "Ask · writing".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub preview: Option<String>,
    /// The task writing an answer now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub live_task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub messages: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiThreadChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub choice: Option<AiModelChoice>,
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
pub struct Automation {
    pub id: String,
    pub target: AutomationTarget2,
    #[wire(max_length = 60)]
    pub label: String,
    pub events: Vec<AutomationEventsItem>,
    pub paused: bool,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub last: Option<AutomationResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub waiting: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 60)]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationCreated {
    pub automation: Automation,
    /// A webhook's signing secret, shown once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub secret: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AutomationInput {
    pub target: AutomationInputTarget,
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    pub events: Vec<AutomationInputEventsItem>,
    /// A webhook's https address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 1000)]
    pub url: Option<String>,
    /// A Markdown export's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 60)]
    pub folder: Option<String>,
    /// A Readwise access token, written once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 400)]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub hook: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookHistory {
    pub book_id: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub started: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finishes: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rating: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_read: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub started_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finish_days: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookMarks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub next: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["loved", "liked", "not", null]}"#
    )]
    pub rating: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookMarksChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub finished: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hidden: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<bool>,
    /// loved, liked or not; an empty string clears it.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rating: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookPrivacy {
    pub revision: i64,
    pub private: bool,
}

/// Allows a provider, or changes its bounds: both bounds for a provider that reports a cost, neither for one
/// that doesn't. revision is the consent the reader saw, null for a first consent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ConsentChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub per_task: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub daily: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub revision: Option<i64>,
}

/// What allowing a reader-key provider means: where the text goes, who pays and, where the provider reports a
/// cost per request, the spend bounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ConsentTerms {
    pub provider: String,
    pub label: String,
    pub recipients: Vec<String>,
    pub data_handling: String,
    pub cost: String,
    /// Where the reader disables or deletes the key. WordPerch can't.
    pub keys_page: String,
    /// The provider reports a cost per request, so spend bounds apply
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub metered: Option<bool>,
    /// Where to set a spending limit at a provider that reports no cost per request
    #[serde(default)]
    #[wire(optional, nullable)]
    pub limits_page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub defaults: Option<SpendBounds>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub consent: Option<SpendConsent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialInput {
    /// Kept encrypted on the server and never returned.
    #[wire(min_length = 8, max_length = 8192, write_only)]
    pub secret: String,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 60)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialList {
    pub slots: Vec<CredentialSlot>,
    pub credentials: Vec<CredentialStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialSlot {
    pub kind: CredentialSlotKind,
    pub provider: String,
    pub method: CredentialSlotMethod,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialSlotKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialSlotMethod {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "oauth")]
    Oauth,
    #[serde(rename = "password_exchange")]
    PasswordExchange,
    #[serde(rename = "token")]
    Token,
}

/// A secret the reader keeps in the vault, without its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialStatus {
    /// Opaque. It stays the same when the secret is replaced.
    pub handle: String,
    pub kind: CredentialStatusKind,
    pub provider: String,
    pub method: CredentialStatusMethod,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub label: Option<String>,
    pub state: CredentialStatusState,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusMethod {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "oauth")]
    Oauth,
    #[serde(rename = "password_exchange")]
    PasswordExchange,
    #[serde(rename = "token")]
    Token,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "expired")]
    Expired,
}

/// What an export holds (F-14). An empty request body exports everything, as zip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportOptions {
    /// zip is everything, with notes, reading and ask chosen; markdown is one file per note with its id and
    /// revision in frontmatter, under folder; json is wordperch.json alone, which any WordPerch server can import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""zip""#)]
    pub format: Option<ExportOptionsFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub notes: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub reading: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub ask: Option<bool>,
    /// The folder a markdown export's notes go under. Characters a file name can't hold become spaces, and it is
    /// cut to 60 characters; an empty name is WordPerch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""WordPerch""#)]
    pub folder: Option<String>,
    /// Narrows the export to one book.
    #[serde(default)]
    #[wire(optional, nullable, min_length = 1, max_length = 64)]
    pub book: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ExportOptionsFormat {
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "json")]
    Json,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackInput {
    pub kind: FeedbackInputKind,
    #[wire(min_length = 1, max_length = 4000)]
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 8000)]
    pub diagnostics: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackInputKind {
    #[serde(rename = "idea")]
    Idea,
    #[serde(rename = "problem")]
    Problem,
    #[serde(rename = "book")]
    Book,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackItem {
    pub id: String,
    pub reader: String,
    pub kind: FeedbackItemKind,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_title: Option<String>,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub diagnostics: Option<String>,
    pub state: FeedbackItemState,
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reply: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reply_up_to: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackItemKind {
    #[serde(rename = "idea")]
    Idea,
    #[serde(rename = "problem")]
    Problem,
    #[serde(rename = "book")]
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum FeedbackItemState {
    #[serde(rename = "new")]
    New,
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "done")]
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FinishChange {
    pub book_id: String,
    /// The finish to move or remove, in epoch seconds
    #[serde(default)]
    #[wire(optional, nullable)]
    pub at: Option<i64>,
    /// Its new time, or a finish to add
    #[serde(default)]
    #[wire(optional, nullable)]
    pub to: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FinishDates {
    pub finishes: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FontRename {
    #[wire(min_length = 1, max_length = 80)]
    pub family: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct GoalsChange {
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1000)]
    pub books_per_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1440)]
    pub minutes_per_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub bookmarks: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub places: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub marks: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ratings: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reading_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finishes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub goals: Option<i64>,
    /// Collections and smart shelves put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shelves: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub already_here: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub missing_books: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub unplaced: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    pub items: Vec<InboxItem>,
    pub unread: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: String,
    pub kind: InboxItemKind,
    pub title: String,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    pub at: i64,
    pub unread: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub waits_for: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum InboxItemKind {
    #[serde(rename = "book")]
    Book,
    #[serde(rename = "books")]
    Books,
    #[serde(rename = "xray")]
    Xray,
    #[serde(rename = "admin")]
    Admin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligenceChange {
    pub revision: i64,
    pub settings: IntelligencePreferences,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligencePreferences {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub default_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tasks: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub favorites: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_only: Option<bool>,
    /// Use the ordered favorites to rank authorized local models for Automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub rank_favorites: Option<bool>,
    /// With the reader's own OpenRouter key, use free models only (#207). While on, a paid endpoint is never
    /// chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub open_router_free_only: Option<bool>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["string", "null"], "default": null, "description": "The :free model the reader chose, or null for their server's choice."}"#
    )]
    pub open_router_free_model: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["integer", "null"], "default": null, "description": "When the reader accepted that OpenRouter's free models may keep and use the text they send (#207), in epoch seconds; null until they do or after they withdraw it. While Free models only is on, nothing runs on OpenRouter without it (openrouter_free_consent_required)."}"#
    )]
    pub open_router_free_accepted_at: Option<i64>,
    /// The models the reader starred in the chat's model menu (#241), in the order they starred them. Changed
    /// only by PUT .../ai/models/favorites; a Settings save keeps them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 24)]
    pub chat_favorites: Option<Vec<AiModelChoice>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct IntelligenceState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub settings: Option<IntelligencePreferences>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub models: Option<Vec<ModelOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<ModelReceipt>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_private: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_revision: Option<i64>,
    /// The reader's own totals. Absent on shared screens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub usage: Option<UsageSummary>,
    /// Matched model evaluations for this reader. Empty on displays or without sufficient evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reviews: Option<Vec<ModelReview>>,
    /// The authorized model Automatic resolves to before dispatch.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub automatic_model_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryAccount {
    /// The library's key.
    #[wire(pattern = "^[a-z0-9]{1,16}$")]
    pub id: String,
    #[wire(max_length = 80)]
    pub name: String,
    /// What the library calls the key, as a field label.
    pub credential: String,
    pub state: LibraryAccountState,
    /// The account's name there.
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub account: Option<String>,
    /// When it was linked, in seconds since 1970.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub linked_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum LibraryAccountState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "not_linked")]
    NotLinked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryAccounts {
    pub libraries: Vec<LibraryAccount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ModelReceipt {
    pub id: String,
    pub task: String,
    pub model: String,
    pub destination: String,
    /// started, completed, sources, cancelled, failed, refused (the provider didn't run it) or unknown
    pub state: String,
    pub time: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub provider: Option<String>,
    /// none (this server or a practice sample), allowance (a plan), estimate (provider-estimated credits),
    /// confirmed (reported usage) or unknown. A missing cost never means free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""none""#)]
    pub charge: Option<ModelReceiptCharge>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub input_tokens: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub output_tokens: Option<i64>,
    /// Millionths of currency
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub currency: Option<String>,
    /// Set only when the provider answered with a different model
    #[serde(default)]
    #[wire(optional, nullable)]
    pub requested_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"type": ["string", "null"], "enum": ["not_charged", null]}"#)]
    pub resolution: Option<serde_json::Value>,
    /// The receipt of the answer this one was compared with (#67).
    #[serde(default)]
    #[wire(optional, nullable)]
    pub compares: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ModelReceiptCharge {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "allowance")]
    Allowance,
    #[serde(rename = "estimate")]
    Estimate,
    #[serde(rename = "confirmed")]
    Confirmed,
    #[serde(rename = "unknown")]
    Unknown,
}

/// Reviewed task outcomes and measured completion times for a currently available model revision. Usage and
/// cost are tracked separately.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ModelReview {
    pub model_id: String,
    pub task: String,
    pub pack: String,
    pub cohort: String,
    pub useful: i64,
    pub answerable: i64,
    pub abstained: i64,
    pub cold_p95_ms: i64,
    pub warm_p95_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NewAiThread {
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub choice: Option<AiModelChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    pub name: String,
    #[wire(constant = "instance_administrator")]
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushConfig {
    /// P-256 public key, base64url, 65 octets
    pub web_push_key: String,
    pub relay: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushDeviceInput {
    #[wire(max_length = 60)]
    pub name: String,
    pub transport: PushDeviceInputTransport,
    /// An https push endpoint, or an APNs device token (hex) for relay
    #[wire(max_length = 1000)]
    pub endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub p256dh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub auth: Option<String>,
    /// News the reader routes to phones only reaches phones
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""phone""#)]
    pub form: Option<PushDeviceInputForm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = -840, maximum = 840)]
    pub utc_offset_minutes: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PushDeviceInputForm {
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "tablet")]
    Tablet,
    #[serde(rename = "computer")]
    Computer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PushDeviceInputTransport {
    #[serde(rename = "webpush")]
    Webpush,
    #[serde(rename = "unifiedpush")]
    Unifiedpush,
    #[serde(rename = "relay")]
    Relay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushTestResult {
    pub sent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Reader {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    #[wire(constant = "reader")]
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub permissions: Option<ReaderPermissions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderData {
    pub books: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub since: Option<i64>,
    pub notes: i64,
    pub highlights: i64,
    pub asks: i64,
    pub ask_keep_days: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderFont {
    pub id: String,
    pub family: String,
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub weight: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub variable: Option<bool>,
    pub format: ReaderFontFormat,
    pub file_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub scripts: Option<Vec<String>>,
    pub size: i64,
    pub sha256: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderFontFormat {
    #[serde(rename = "ttf")]
    Ttf,
    #[serde(rename = "otf")]
    Otf,
    #[serde(rename = "woff")]
    Woff,
    #[serde(rename = "woff2")]
    Woff2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderFonts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fonts: Option<Vec<ReaderFont>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_file_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_fonts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_total_bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPluginChange {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPlugins {
    pub plugins: Vec<ReaderPlugin>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPreferences {
    /// Every setting the server keeps for the reader, defaults filled in. notify.newBooks, notify.xray and
    /// notify.admin are every, phone, inbox or off; notify.quiet is off, 21-7, 22-7 or 23-8;
    /// notify.whileReading is hold or alert; notify.reminder is off or 19:00 to 22:00 on the hour; ask.keepDays
    /// is 7, 30, 90, 365 or 0; library.missingVolumes is show or hide (#136); ui.language is device, en, es or
    /// en-XA (the pseudo-locale).
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPreferencesChange {
    #[wire(schema = r#"{"type": "object", "additionalProperties": {"type": "string"}, "minProperties": 1}"#)]
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderShelf {
    pub id: String,
    pub kind: ReaderShelfKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub rules: Option<ShelfRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort: Option<ReaderShelfSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub home: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub mine: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub holds: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderShelfKind {
    #[serde(rename = "collection")]
    Collection,
    #[serde(rename = "smart")]
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderShelfSort {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "title")]
    Title,
    #[serde(rename = "author")]
    Author,
    #[serde(rename = "manual")]
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderShelves {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub mine: Option<Vec<ReaderShelf>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<Vec<ReaderShelf>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_shelves: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_books: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub libraries: Option<Vec<ShelfLibrary>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSignIn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kavita: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub oidc: Option<OidcMethod>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub linked: Option<ReaderSignInLinked>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct ReaderSignInLinked {
    pub linked_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub signed_in_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppCreated {
    pub password: ReadingAppPassword,
    /// Shown once; never stored or returned again
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppDownload {
    pub book_id: String,
    pub title: String,
    #[wire(format = "int64")]
    pub downloaded_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppList {
    pub passwords: Vec<ReadingAppPassword>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppPassword {
    pub id: String,
    pub label: String,
    /// The Basic username to give the reading app
    #[wire(pattern = "^wp-[a-z2-9]{10}$")]
    pub login: String,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    /// Every book downloaded with this password
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub downloads: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<ReadingAppDownload>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingDay {
    pub day: i64,
    pub minutes: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingGoals {
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1000)]
    pub books_per_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1440)]
    pub minutes_per_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListAdd {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub list_id: Option<ProviderId>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListDetail {
    pub id: ProviderId,
    pub title: String,
    pub books: Vec<ShelfBook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListSummary {
    pub id: ProviderId,
    pub title: String,
    pub count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub promoted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub has: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingLists {
    pub lists: Vec<ReadingListSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingStats {
    pub zone: String,
    /// Days since 1970-01-01 in zone
    pub today: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub counting_since: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub counting_since_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub week: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub month: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub year: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub streak: Option<ReadingStreak>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub words_per_minute: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub days: Option<Vec<ReadingDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<Vec<BookHistory>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub goals: Option<ReadingGoals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes_today: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingStreak {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub longest: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub read_today: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptResolution {
    /// The reader checked with the provider that an unknown request wasn't charged
    pub not_charged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfBooksChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub add: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub remove: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<ShelfInputKind>,
    #[wire(min_length = 1, max_length = 80)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 500)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub rules: Option<ShelfRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort: Option<ShelfInputSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub home: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfInputKind {
    #[serde(rename = "collection")]
    Collection,
    #[serde(rename = "smart")]
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfInputSort {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "title")]
    Title,
    #[serde(rename = "author")]
    Author,
    #[serde(rename = "manual")]
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfLibrary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfOrder {
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfPreview {
    pub books: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sample: Option<Vec<String>>,
}

/// Every rule given must match; a list matches any of its values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfRules {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub authors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub series: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub genres: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub formats: Option<Vec<ShelfRulesFormatsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub states: Option<Vec<ShelfRulesStatesItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ratings: Option<Vec<ShelfRulesRatingsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 36500)]
    pub added_within_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub min_hours: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub max_hours: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub libraries: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesFormatsItem {
    #[serde(rename = "epub")]
    Epub,
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "comic")]
    Comic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesRatingsItem {
    #[serde(rename = "loved")]
    Loved,
    #[serde(rename = "liked")]
    Liked,
    #[serde(rename = "not")]
    Not,
    #[serde(rename = "unrated")]
    Unrated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesStatesItem {
    #[serde(rename = "unread")]
    Unread,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "finished")]
    Finished,
}

/// Most per request and per day, in millionths of a US dollar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpendBounds {
    pub per_task: i64,
    pub daily: i64,
}

/// The reader's one-time consent to a provider that sends text off this server on their own key. Bounds are
/// null for a provider that reports no cost per request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpendConsent {
    pub provider: String,
    pub per_task: Option<i64>,
    pub daily: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub currency: Option<String>,
    pub accepted_at: i64,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StatsPeriod {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books_finished: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub active_days: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct UpNextOrder {
    pub books: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceAvailability {
    pub available: bool,
    /// The account the voice uses, as the reader knows it.
    pub account: String,
    /// Why not, in words to show the reader.
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["codex_operator_only", "codex_voice_off", "codex_voice_unavailable", "signed_out", null]}"#
    )]
    pub code: Option<serde_json::Value>,
}
