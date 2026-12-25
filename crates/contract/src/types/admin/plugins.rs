use serde::{Deserialize, Serialize};

use crate::types::SettingInfo;
use crate::wire::Wire;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether WordPerch shipped or signed this build. Any other runs only while developer plugins are on."
    )]
    pub reviewed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What the plugin says it does. Shown to the owner before approval; older plugins say nothing."
    )]
    pub declares: Option<PluginDeclaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The vendor's program an AI plugin runs in the sandbox. Shown to the owner before approval."
    )]
    pub runs: Option<PluginProgram>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Why a signed block list stopped this version. It doesn't run and can't be approved."
    )]
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginProgram {
    pub name: String,
    pub version: String,
    pub vendor: String,
    #[wire(description = "The vendor's terms")]
    pub terms: String,
    #[wire(description = "Where the server downloads it from, once the owner approves that download")]
    pub sources: Vec<String>,
    #[wire(description = "The only hosts it can reach")]
    pub hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The host of the page where readers sign in to it, when it needs an account"
    )]
    pub sign_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Present when WordPerch hasn't reviewed the program: who is responsible for the vendor's terms"
    )]
    pub notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginDeclaration {
    #[wire(description = "The WordPerch contracts it implements")]
    pub provides: Vec<PluginContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub data: Option<PluginData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginContract {
    #[wire(description = "Such as library, agent-harness, reading-aloud or voice-agent")]
    pub contract: String,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginData {
    #[wire(description = "What leaves the server, in the plugin's words")]
    pub sends: String,
    #[wire(description = "Who receives it")]
    pub to: String,
    #[wire(description = "What is kept, and where")]
    pub kept: String,
    pub paid_by: PluginPayer,
    pub sign_in: PluginSignIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PluginPayer {
    Nobody,
    Owner,
    Reader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PluginSignIn {
    None,
    OwnerKey,
    Reader,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginFolders {
    #[wire(description = "What the plugin calls them, such as Music folders")]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub help: Option<String>,
    pub folders: Vec<PluginFolder>,
    #[wire(description = "Folders inside the shared folder that can still be chosen")]
    pub available: Vec<String>,
    #[wire(description = "Whether the server can see the shared folder")]
    pub reachable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginFolder {
    pub id: String,
    #[wire(description = "Its name inside the shared folder; empty for the whole shared folder")]
    pub directory: String,
    #[wire(description = "Files the plugin can use")]
    pub ready: u32,
    #[wire(description = "Files found but not read yet")]
    pub waiting: u32,
    #[wire(description = "Files that are damaged or in a format the plugin can't use")]
    pub unreadable: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub looked_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Why the plugin's last look stopped early: folder_unavailable, folder_empty, folder_too_large or reader_unavailable. What it knew before is kept."
    )]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginFolderChoice {
    #[wire(description = "One of the available folders, or empty for the whole shared folder")]
    pub directory: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginList {
    pub plugins: Vec<PluginInfo>,
    pub retained_after_unload: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub developer: Option<PluginDeveloper>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginDeveloper {
    #[wire(description = "Whether plugins WordPerch hasn't reviewed may run")]
    pub on: bool,
    #[serde(default)]
    #[wire(description = "On because this server already ran plugins before the setting existed")]
    pub kept: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginDeveloperChange {
    pub on: bool,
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
    #[wire(description = "The trusted key that signed the catalog listing this package")]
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
    #[wire(description = "The OCI registry address of the plugin catalog, such as ghcr.io/example/plugins")]
    #[wire(max_length = 2000)]
    pub url: String,
    #[wire(
        schema = r#"{"type": "array", "minItems": 1, "maxItems": 5, "items": {"type": "string", "description": "A cosign public key: P-256, in PEM"}}"#
    )]
    pub public_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub access: Option<PluginPullAccess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub channel: Option<PluginChannel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginChannel {
    pub namespace: String,
    pub name: String,
    #[wire(description = "Plugin identifiers resolved from this channel on this server")]
    pub plugins: Vec<String>,
    pub curators: Vec<String>,
    pub verifiers: Vec<String>,
    #[wire(description = "Maximum validity of a channel and its qualification, in seconds")]
    pub maximum_age: i64,
    pub host: String,
    pub sdk: String,
    pub runner: String,
    pub policy: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Local helper bundle digest when checking a native channel")]
    pub helpers: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginPullAccess {
    #[wire(description = "Authorized repository path on this registry, including its children")]
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub username: Option<String>,
    #[wire(
        description = "Pull-only password or bearer token, write only",
        min_length = 1,
        max_length = 8192
    )]
    pub secret: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ca: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub expires_at: Option<i64>,
}

impl std::fmt::Debug for PluginPullAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginPullAccess").finish_non_exhaustive()
    }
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
    #[wire(description = "The first 16 hex characters of the SHA-256 of the key's DER form")]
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
