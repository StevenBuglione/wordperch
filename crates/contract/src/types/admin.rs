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
pub struct AdminAiTasks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub running: Option<Vec<AiTask>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recent: Option<Vec<AiTask>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub readers_running: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCredential {
    pub kind: AdminCredentialKind,
    pub provider: String,
    pub state: AdminCredentialState,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminCredentialKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminCredentialState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "expired")]
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminDevice {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHome {
    pub ai: bool,
    #[wire(description = "Whether the server has a pinned local model.")]
    pub ai_available: bool,
    #[serde(default)]
    #[wire(optional, nullable, format = "date")]
    pub frozen: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pinned: Option<String>,
    pub themes: Vec<AdminHomeTheme>,
    pub dates: Vec<AdminHomeDate>,
    pub today: AdminHomeEdition,
    pub tomorrow: AdminHomeEdition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub ai: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub frozen: Option<bool>,
    #[wire(description = "A theme or date to pin, or an empty string to unpin.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub turn_off: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub turn_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeDate {
    pub id: String,
    pub title: String,
    #[wire(format = "date")]
    pub starts: String,
    #[wire(format = "date")]
    pub ends: String,
    pub words: Vec<String>,
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeDateInput {
    #[wire(min_length = 2, max_length = 40)]
    pub title: String,
    #[wire(format = "date")]
    pub starts: String,
    #[wire(format = "date")]
    pub ends: String,
    #[wire(
        schema = r#"{"type": "array", "minItems": 1, "maxItems": 8, "items": {"type": "string", "maxLength": 40}}"#
    )]
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeEdition {
    #[wire(format = "date")]
    pub day: String,
    pub source: AdminHomeEditionSource,
    pub rows: Vec<AdminHomeRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminHomeEditionSource {
    #[serde(rename = "rules")]
    Rules,
    #[serde(rename = "model")]
    Model,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeRow {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    #[wire(description = "How many books the row offers the household.")]
    pub books: i64,
    #[wire(description = "The first few books' titles.")]
    pub sample: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHomeTheme {
    pub id: String,
    pub title: String,
    #[wire(description = "Its current or next window, such as Oct 1 – Oct 31.")]
    pub window: String,
    pub showing: bool,
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminLibraries {
    pub libraries: Vec<AdminLibrary>,
    pub kinds: Vec<LibraryKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminLibrary {
    #[wire(description = "The library's connection. Another library's is member-<key>.")]
    #[wire(max_length = 128)]
    pub id: String,
    #[wire(max_length = 80)]
    pub name: String,
    #[wire(description = "The kind's name, such as Kavita.")]
    pub kind: String,
    #[wire(description = "Where the library is, as the owner gave it.")]
    #[wire(max_length = 2048)]
    pub location: String,
    #[wire(description = "The library readers sign in to. It stays first and can only be replaced.")]
    pub first: bool,
    pub state: AdminLibraryState,
    #[wire(description = "Null before a reader's first sync of it.")]
    #[wire(minimum = 0)]
    pub books: Option<i64>,
    #[wire(description = "Its kind has accounts of its own, so readers could link theirs.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub accounts: Option<bool>,
    #[wire(description = "Readers link their own accounts there, and see it as those accounts allow.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub reader_accounts: Option<bool>,
    #[wire(description = "How many readers have linked their account there.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, default = "0")]
    pub linked_readers: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminLibraryState {
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "disabled")]
    Disabled,
    #[serde(rename = "unavailable")]
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminMetadataJob {
    pub id: String,
    pub series_id: String,
    pub title: String,
    pub reader: String,
    pub visibility: String,
    pub recipe: String,
    pub state: String,
    pub attempt: i64,
    pub completed_stages: i64,
    pub total_stages: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminMetadataJobs {
    pub jobs: Vec<AdminMetadataJob>,
    pub running: i64,
    pub queued: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminOverview {
    pub version: String,
    pub uptime_seconds: i64,
    pub kavita_origin: Option<String>,
    #[wire(description = "The catalogue size when a reader last opened the whole library")]
    pub books: Option<i64>,
    pub readers: i64,
    pub devices: i64,
    pub plugins: i64,
    pub plugins_waiting: i64,
    pub sign_in_covers: i64,
    pub health: ServerHealth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminReader {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub signed_in: bool,
    pub devices: Vec<AdminDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub oidc_linked: Option<bool>,
    #[wire(
        description = "The secrets the reader keeps in the credential vault: which ones and their state, never a value or handle."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub credentials: Option<Vec<AdminCredential>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminReaders {
    pub readers: Vec<AdminReader>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "One agent image: its content-addressed ID, what it was built from, and whether the engine's image still matches that record. It is used only while it matches."
)]
pub struct AgentImage {
    #[wire(description = "The image ID, which is the digest of its content")]
    #[wire(pattern = "^sha256:[0-9a-f]{64}$")]
    pub digest: String,
    #[wire(description = "The program version. Null for an image built before WordPerch recorded it.")]
    pub version: Option<String>,
    #[wire(description = "The recipe revision")]
    pub revision: Option<String>,
    #[wire(description = "The SHA-256 of the unmodified program")]
    pub program_sha256: Option<String>,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "One run of an agent program, for the owner. It never names a reader or holds what the program printed."
)]
pub struct AgentRun {
    #[wire(
        description = "credentials: a sign-in a run refreshed, written back by the server. Only the outcome and time are kept."
    )]
    pub kind: AgentRunKind,
    #[wire(format = "int64")]
    pub started_at: i64,
    #[wire(description = "How long it ran. Null while it runs.")]
    #[wire(format = "int64")]
    pub seconds: Option<i64>,
    #[wire(description = "discarded: a refreshed sign-in that another run had already replaced")]
    pub outcome: AgentRunOutcome,
    #[wire(description = "Why it was refused or failed")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AgentRunKind {
    #[serde(rename = "status")]
    Status,
    #[serde(rename = "sign_in")]
    SignIn,
    #[serde(rename = "sign_out")]
    SignOut,
    #[serde(rename = "explain")]
    Explain,
    #[serde(rename = "other")]
    Other,
    #[serde(rename = "credentials")]
    Credentials,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AgentRunOutcome {
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "discarded")]
    Discarded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeStatus {
    pub engine: Option<ContainerEngine>,
    #[wire(description = "Set when the engine runs as root")]
    pub warning: Option<String>,
    #[wire(description = "Why no engine can be used, when none can")]
    pub unavailable: Option<String>,
    pub harnesses: Vec<HarnessReadiness>,
    #[wire(description = "Daily checks applied only while idle, or only when the owner asks")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub updates: Option<AgentRuntimeStatusUpdates>,
    #[wire(description = "Each agent program's egress proxy (#176). Empty without an engine.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub egress: Option<Vec<EgressView>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AgentRuntimeStatusUpdates {
    #[serde(rename = "daily")]
    Daily,
    #[serde(rename = "manual")]
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    pub label: String,
    #[wire(description = "The key's last four characters")]
    pub hint: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub libraries: Option<Vec<String>>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub expires_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub expired: Option<bool>,
    #[wire(description = "Requests logged in the last 90 days")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub uses: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<ApiKeyUse>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCreated {
    pub key: ApiKey,
    #[wire(description = "Shown once; never stored or returned again")]
    #[wire(pattern = "^wpk_[A-Za-z0-9_-]{43}$")]
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    #[wire(description = "A reader's key takes any of the reader scopes; the owner's key takes admin alone")]
    #[wire(min_items = 1)]
    pub scopes: Vec<ApiKeyInputScopesItem>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["array", "null"], "maxItems": 50, "items": {"type": "string", "maxLength": 200}, "description": "A reader's key only: the libraries it may see; null for all"}"#
    )]
    pub libraries: Option<Vec<String>>,
    #[wire(description = "Null for a key that lasts until it is revoked")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 3650)]
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ApiKeyInputScopesItem {
    #[serde(rename = "library:read")]
    LibraryRead,
    #[serde(rename = "notes:read")]
    NotesRead,
    #[serde(rename = "notes:write")]
    NotesWrite,
    #[serde(rename = "progress:read")]
    ProgressRead,
    #[serde(rename = "admin")]
    Admin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyLibrary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyList {
    pub keys: Vec<ApiKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub libraries: Option<Vec<ApiKeyLibrary>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyUse {
    pub method: String,
    pub path: String,
    pub status: i64,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContainerEngine {
    pub kind: ContainerEngineKind,
    pub version: String,
    pub rootless: bool,
    #[wire(
        description = "Docker Desktop or a Podman machine on macOS or Windows, running in the user's own virtual machine."
    )]
    pub virtual_machine: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ContainerEngineKind {
    #[serde(rename = "podman")]
    Podman,
    #[serde(rename = "docker")]
    Docker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CuratorGrant {
    pub id: String,
    pub name: String,
    pub curator: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CuratorGrantUpdate {
    pub curator: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "A refused request. Never content, headers or credentials, which the proxy never sees.")]
pub struct EgressRefusalView {
    pub at: Option<String>,
    pub method: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "One provider's egress proxy: started when its agent first needs it, then health-checked and restarted by the server."
)]
pub struct EgressView {
    pub provider: String,
    pub label: String,
    #[wire(description = "stopped: no agent has needed it yet")]
    pub state: EgressViewState,
    #[wire(
        description = "Hosts it admits on port 443: the provider's declared hosts and its own hooks' granted hosts"
    )]
    pub hosts: Vec<String>,
    pub open_web: bool,
    #[wire(description = "When the running proxy started, or the last start failed")]
    #[wire(format = "int64")]
    pub since: Option<i64>,
    pub restarts: i64,
    #[wire(description = "The last start or health-check failure")]
    pub problem: Option<String>,
    #[wire(format = "int64")]
    pub admitted: i64,
    #[wire(format = "int64")]
    pub refused: i64,
    #[wire(description = "Most recent first")]
    pub refusals: Vec<EgressRefusalView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum EgressViewState {
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "restarting")]
    Restarting,
    #[serde(rename = "failed")]
    Failed,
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
#[wire(
    description = "What members of a provider group may do. A reader in several groups gets everything any of them allows."
)]
pub struct GroupPermission {
    #[wire(max_length = 128)]
    pub group: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub libraries: Option<Vec<ProviderId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub download: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub upload: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub metadata: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub intelligence: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessCheck {
    #[wire(format = "int64")]
    pub at: i64,
    pub outcome: HarnessCheckOutcome,
    #[wire(description = "Why a check failed, for the owner. A failed check keeps the working image.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reasons: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HarnessCheckOutcome {
    #[serde(rename = "updated")]
    Updated,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "waiting_for_idle")]
    WaitingForIdle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessReadiness {
    pub id: String,
    pub label: String,
    #[wire(description = "The version the recipe expects")]
    pub version: String,
    pub installed: Option<String>,
    pub state: HarnessReadinessState,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_check: Option<HarnessCheck>,
    #[wire(description = "The image it runs now (#177). Only with an engine.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub image: Option<AgentImage>,
    #[wire(description = "The image kept for one-step rollback")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub previous: Option<AgentImage>,
    #[wire(description = "Its last runs, newest first (#175)")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub runs: Option<Vec<AgentRun>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HarnessReadinessState {
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "update_available")]
    UpdateAvailable,
    #[serde(rename = "not_installed")]
    NotInstalled,
    #[serde(rename = "needs_engine")]
    NeedsEngine,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "The owner's identity provider, password sign-in and group permissions. Never holds the client secret."
)]
pub struct IdentitySetup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["environment", "admin", null]}"#
    )]
    pub source: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub issuer: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub client_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub has_secret: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub role_claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub admin_groups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reader_groups: Option<Vec<String>>,
    pub redirect_uri: String,
    pub logout_uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub password_sign_in: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub password_sign_in_forced: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub groups: Option<Vec<GroupPermission>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentitySetupChange {
    pub issuer: String,
    pub client_id: String,
    #[wire(description = "Null keeps the kept secret; empty removes it")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub client_secret: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub role_claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub admin_groups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reader_groups: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct InviteReaderRequest {
    #[wire(min_length = 1, max_length = 80)]
    pub upstream_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(min_properties = 1)]
#[wire(description = "At least one of the two. Turning readerAccounts off keeps the links readers made.")]
pub struct LibraryChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub enabled: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reader_accounts: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LibraryConfiguration {
    #[wire(format = "uri")]
    pub origin: String,
    pub auth_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LibraryConfigured {
    pub version: String,
    pub configured: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub found: Option<SetupFound>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryKind {
    pub id: String,
    pub name: String,
    #[wire(description = "What its location is, as a field label.")]
    pub location: String,
    pub example: String,
    #[wire(description = "The label of the credential it needs, or null for none.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub credential: Option<String>,
    #[wire(description = "It has accounts of its own, so each reader can link theirs.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub accounts: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryOrder {
    #[wire(
        schema = r#"{"type": "array", "items": {"type": "string", "maxLength": 128}, "description": "Every library beside the first, once each."}"#
    )]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LocalProviderGrant {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub can_schedule: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LocalProviderGrantUpdate {
    pub allowed: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub can_schedule: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MatchBook {
    pub work: String,
    pub title: String,
    #[wire(description = "The library of the work's first entry, in the owner's order.")]
    pub library: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub writers: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    pub service: String,
    pub destination: String,
    pub tasks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub billing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewLibrary {
    #[wire(description = "A kind's id.")]
    pub provider: String,
    #[wire(min_length = 1, max_length = 80)]
    pub name: String,
    #[wire(min_length = 1, max_length = 2048)]
    pub location: String,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 4096)]
    pub credential: Option<String>,
    #[wire(description = "Readers link their own accounts there. Only for a kind with accounts.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub reader_accounts: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasswordSignInChange {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub status: PluginStatus,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<String>,
    pub file: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub permissions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub granted: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub settings: Option<Vec<SettingInfo>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginList {
    pub plugins: Vec<PluginInfo>,
    pub retained_after_unload: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginProblem {
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistry {
    pub id: String,
    pub label: String,
    pub url: String,
    pub keys: Vec<PluginRegistryKey>,
    #[wire(format = "int64")]
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    #[wire(description = "Asked for beyond what the installed version was granted")]
    pub new_permissions: Vec<String>,
    #[wire(description = "The trusted key that signed the package's digest; null when none did")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub signed_by: Option<String>,
    pub compatible: bool,
    #[wire(description = "The installed version")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub installed: Option<String>,
    pub action: PluginRegistryEntryAction,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PluginRegistryEntryAction {
    #[serde(rename = "install")]
    Install,
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "installed")]
    Installed,
    #[serde(rename = "unavailable")]
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    #[wire(description = "The index, https only")]
    #[wire(max_length = 2000)]
    pub url: String,
    #[wire(
        schema = r#"{"type": "array", "minItems": 1, "maxItems": 5, "items": {"type": "string", "description": "A raw 32-byte ed25519 public key in base64"}}"#
    )]
    pub public_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryInstall {
    pub plugin: String,
    pub version: String,
    #[wire(description = "The permissions the owner saw and approves")]
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryKey {
    #[wire(description = "The first 16 hex characters of the key's SHA-256")]
    pub id: String,
    #[wire(format = "int64")]
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryList {
    pub registries: Vec<PluginRegistry>,
    #[wire(description = "WordPerch's own shipped keys, trusted for every registry")]
    pub default_keys: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryListing {
    pub registry: PluginRegistry,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    pub plugins: Vec<PluginRegistryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
pub enum PluginStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "AWAITING_APPROVAL")]
    AwaitingApproval,
    #[serde(rename = "NEEDS_SETTINGS")]
    NeedsSettings,
    #[serde(rename = "DISABLED")]
    Disabled,
    #[serde(rename = "FAILED")]
    Failed,
    #[serde(rename = "INVALID")]
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(
    schema = r#"{"description": "A library's own ID for a series, writer, reading list or section. Treat it as opaque text. A server sends an ID that is a plain number as a JSON number, so apps from before #90 keep working; send either form back. With several libraries (#186), another library's IDs are written @<key>/<id>, and a first library's ID that starts with @ is written @/<id>.", "type": ["string", "integer"], "minLength": 1, "maxLength": 275}"#
)]
pub struct ProviderId(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderInvitation {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub code: String,
    #[wire(description = "UTC Unix seconds")]
    #[wire(format = "int64")]
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "What the owner lets a reader do on top of their Kavita account. Omitted fields allow everything; libraries null means every library the Kavita account lists."
)]
pub struct ReaderPermissions {
    #[serde(default)]
    #[wire(optional, nullable, max_items = 1000)]
    pub libraries: Option<Vec<ProviderId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub download: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub upload: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub metadata: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub intelligence: Option<bool>,
    #[wire(description = "Requests sent to a model in any 24 hours; null for no limit")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 100000)]
    pub daily_requests: Option<i64>,
    #[wire(description = "Requests sent to a model in any 30 days; null for no limit. Never below dailyRequests.")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 100000)]
    pub monthly_requests: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderPermissionsPage {
    #[wire(format = "uuid")]
    pub reader: String,
    pub name: String,
    pub permissions: ReaderPermissions,
    pub libraries: Vec<ReaderPermissionsPageLibrariesItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub libraries_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub oidc_linked: Option<bool>,
    #[wire(description = "The email the owner expects this reader to sign in with at the provider")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sign_in_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["owner", "groups", null], "description": "Who set these permissions; null for the default"}"#
    )]
    pub set_by: Option<serde_json::Value>,
    #[wire(description = "The provider groups named at the reader's last sign-in")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub usage: Option<UsageSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct ReaderPermissionsPageLibrariesItem {
    pub id: ProviderId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderSignInEmail {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderUsage {
    pub reader: String,
    pub name: String,
    pub usage: UsageSummary,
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
        schema = r#"{"enum": ["library", "preview", "invite", "read", null]}"#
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SourceReplacementInput {
    #[wire(format = "uuid")]
    pub review_id: String,
    pub auth_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SourceReplacementPreview {
    #[wire(format = "uuid")]
    pub review_id: String,
    #[wire(minimum = 1)]
    pub current_generation: i64,
    #[wire(minimum = 2)]
    pub next_generation: i64,
    #[wire(format = "uri")]
    pub origin: String,
    pub version: String,
    #[wire(minimum = 0)]
    pub available_libraries: i64,
    pub archived: SourceReplacementPreviewArchived,
    pub expires_at: i64,
    pub matches_current_installation: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct SourceReplacementPreviewArchived {
    pub readers: i64,
    pub titles: i64,
    pub checkpoints: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SourceReplacementResult {
    #[wire(minimum = 1)]
    pub generation: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "One provider's spend against the reader's bounds, in millionths of the currency. A request whose cost isn't confirmed counts at its reserved ceiling."
)]
pub struct UsageSpend {
    pub provider: String,
    pub currency: String,
    pub spent: i64,
    pub per_task: i64,
    pub daily: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "A reader's totals over the last 24 hours and 30 days: counts and reported costs only, never tasks, books, models or times."
)]
pub struct UsageSummary {
    #[wire(description = "Requests sent to a model in the last 24 hours")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub day: Option<i64>,
    #[wire(description = "Requests sent to a model in the last 30 days")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub month: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub limits: Option<UsageSummaryLimits>,
    #[wire(description = "Requests whose outcome and charge are unknown")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub uncertain: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub costs: Option<Vec<UsageSummaryCostsItem>>,
    #[wire(description = "Requests whose cost the provider didn't report. Never counted as free.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub unpriced: Option<i64>,
    #[wire(
        description = "The reader's own spend in the last 24 hours against each bound they set for a provider they pay with their own key (#17). Never shown to the owner."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub spend: Option<Vec<UsageSpend>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct UsageSummaryCostsItem {
    pub currency: String,
    #[wire(description = "Millionths of the currency")]
    pub amount: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub estimated: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct UsageSummaryLimits {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub daily: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub monthly: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkMatches {
    pub suggestions: Vec<WorkMatchesSuggestionsItem>,
    pub links: Vec<WorkMatchesLinksItem>,
    pub decisions: Vec<WorkMatchesDecisionsItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(inline)]
pub struct WorkMatchesDecisionsItem {
    pub a: MatchBook,
    pub b: MatchBook,
    pub decision: WorkMatchesDecisionsItemDecision,
    #[wire(description = "Null for the owner's own decision.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub decided_by: Option<String>,
    pub decided_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum WorkMatchesDecisionsItemDecision {
    #[serde(rename = "same")]
    Same,
    #[serde(rename = "different")]
    Different,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(inline)]
pub struct WorkMatchesLinksItem {
    pub work: String,
    pub copy: String,
    pub title: String,
    #[wire(description = "The copy's library.")]
    pub library: String,
    #[wire(description = "The library of the work it joined.")]
    pub joined: String,
    pub link: WorkMatchesLinksItemLink,
    pub linked_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum WorkMatchesLinksItemLink {
    #[serde(rename = "identifier")]
    Identifier,
    #[serde(rename = "hash")]
    Hash,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(inline)]
pub struct WorkMatchesSuggestionsItem {
    pub a: MatchBook,
    pub b: MatchBook,
    #[wire(description = "file: both were read from the same file.")]
    pub reason: WorkMatchesSuggestionsItemReason,
    #[wire(description = "Both works are in one library only.")]
    pub same_library: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum WorkMatchesSuggestionsItemReason {
    #[serde(rename = "file")]
    File,
    #[serde(rename = "isbn")]
    Isbn,
    #[serde(rename = "title_and_author")]
    TitleAndAuthor,
    #[serde(rename = "title")]
    Title,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkPair {
    #[wire(min_length = 1, max_length = 128)]
    pub a: String,
    #[wire(min_length = 1, max_length = 128)]
    pub b: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkSplit {
    pub work: String,
}
