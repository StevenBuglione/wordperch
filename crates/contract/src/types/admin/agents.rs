use serde::{Deserialize, Serialize};

use crate::types::AiTask;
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
    #[wire(description = "The checksum the vendor publishes for the unmodified program: its SHA-256, or its SHA-512")]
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
    #[wire(
        description = "Which version of each agent program this server uses, who signed that choice and where it downloads from (#307)"
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recipes: Option<AgentRecipes>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRecipes {
    #[wire(description = "Null while only the recipes bundled with the server are used")]
    pub registry: Option<AgentRecipeRegistry>,
    pub programs: Vec<AgentRecipe>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRecipeRegistry {
    pub address: String,
    #[wire(description = "The ids of the public keys whose signatures are accepted")]
    pub key_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRecipe {
    pub id: String,
    pub name: String,
    pub version: String,
    #[wire(description = "Counts up when a version's recipe changes")]
    pub revision: u32,
    pub origin: AgentRecipeOrigin,
    #[wire(
        description = "Bundled with the server or signed by WordPerch. A recipe signed only by the owner's own key, or from a plugin WordPerch hasn't reviewed, isn't."
    )]
    pub reviewed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Present when WordPerch hasn't reviewed the recipe: who is responsible for the vendor's terms"
    )]
    pub notice: Option<String>,
    #[wire(description = "The id of the key that signed it. Null for a bundled recipe.")]
    pub signed_by: Option<String>,
    pub vendor: String,
    #[wire(description = "The vendor's terms, to read before approving its download")]
    pub terms: String,
    #[wire(description = "The owner approved downloading this program from the addresses below. Off until then.")]
    pub approved: bool,
    #[wire(format = "int64")]
    pub approved_at: Option<i64>,
    #[wire(
        description = "Every address this server downloads from once approved: the program, then the libraries it needs"
    )]
    pub sources: Vec<String>,
    #[wire(description = "Why this version can't run on the server's processor, when it can't")]
    pub unavailable: Option<String>,
    #[wire(description = "When the registry was last asked for this recipe")]
    #[wire(format = "int64")]
    pub checked_at: Option<i64>,
    #[wire(description = "Why the registry's recipe wasn't taken the last time. The last good recipe stays in use.")]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AgentRecipeOrigin {
    #[serde(rename = "bundled")]
    Bundled,
    #[serde(rename = "wordperch")]
    WordPerch,
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "plugin")]
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRecipeRegistryInput {
    #[wire(description = "An OCI address without a program name, like ghcr.io/example/recipes")]
    #[wire(max_length = 255)]
    pub address: String,
    #[wire(description = "One to five cosign public keys, P-256 in PEM")]
    #[wire(max_items = 5)]
    pub public_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentDownloadApproval {
    pub approved: bool,
    #[wire(description = "The terms address the owner was shown. It must be the program's current one to approve.")]
    #[wire(max_length = 300)]
    pub terms: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRecipeProblem {
    pub code: String,
    pub message: String,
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContainerEngine {
    pub kind: ContainerEngineKind,
    pub version: String,
    pub rootless: bool,
    #[wire(description = "A Podman machine on macOS, running in the user's own virtual machine.")]
    pub virtual_machine: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(
    inline,
    description = "Always podman. The docker value stays for clients that already know it."
)]
pub enum ContainerEngineKind {
    #[serde(rename = "podman")]
    Podman,
    #[serde(rename = "docker")]
    Docker,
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
    #[wire(description = "Present while the server installs or updates it")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub installing: Option<HarnessInstall>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "How far an install has come. The byte counts are there only while it downloads.")]
pub struct HarnessInstall {
    pub phase: HarnessInstallPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub received: Option<i64>,
    #[wire(description = "Left out until the server that sends it says how large it is")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub total: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HarnessInstallPhase {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "downloading")]
    Downloading,
    #[serde(rename = "building")]
    Building,
    #[serde(rename = "checking")]
    Checking,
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
#[serde(transparent)]
#[wire(
    schema = r#"{"description": "A library's own ID for a series, writer, reading list or section. Treat it as opaque text. A server sends an ID that is a plain number as a JSON number, so apps from before #90 keep working; send either form back. With several libraries (#186), another library's IDs are written @<key>/<id>, and a first library's ID that starts with @ is written @/<id>.", "type": ["string", "integer"], "minLength": 1, "maxLength": 275}"#
)]
pub struct ProviderId(pub serde_json::Value);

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
