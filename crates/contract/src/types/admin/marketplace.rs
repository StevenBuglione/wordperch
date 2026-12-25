use serde::{Deserialize, Serialize};

use super::plugins::PluginData;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    pub items: Vec<MarketplaceItem>,
    #[wire(description = "Registries the owner added that couldn't be read just now, and why")]
    pub unread: Vec<MarketplaceUnread>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceUnread {
    pub registry: String,
    pub label: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceRelease {
    #[wire(description = "The name the owner gave this source")]
    pub source: String,
    #[wire(description = "The key ID which signed the listing")]
    pub signer: String,
    #[wire(description = "OCI manifest digest, or the packaged component digest on the offline shelf")]
    pub digest: String,
    pub channel: String,
    #[wire(description = "Opaque approval binding for precisely this listing and its permissions")]
    pub receipt: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub release: Option<MarketplaceRelease>,
    pub id: String,
    pub name: String,
    #[wire(description = "Names a picture the app carries. An app without it shows the category's.")]
    pub icon: String,
    pub category: MarketplaceCategory,
    #[wire(description = "One line")]
    pub summary: String,
    #[wire(description = "Who made the plugin")]
    pub maker: String,
    #[wire(description = "The version Get or Update installs")]
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub installed: Option<String>,
    #[wire(description = "The plugin's own size in bytes. The program it downloads is separate.")]
    #[wire(format = "int64")]
    pub size: i64,
    #[wire(description = "What you get, one line each")]
    pub gets: Vec<String>,
    #[wire(description = "Good to know, one line each")]
    pub know: Vec<String>,
    #[wire(description = "What it can see, one line each")]
    pub sees: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What stops while it is turned off or once it is removed, and what is kept"
    )]
    pub stops: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True when it has settings, keys or data of its own, so removing it can delete them too"
    )]
    pub keeps: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True when it was on before and isn't on this server now, as after a restore. Its settings are kept, and problem says what to do."
    )]
    pub missing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "What leaves the server, who receives it and who pays")]
    pub data: Option<PluginData>,
    #[wire(description = "Sent back with Get, as what the owner saw and allows")]
    pub permissions: Vec<String>,
    #[wire(description = "Whether WordPerch reviewed this package. Items from an added registry usually aren't.")]
    pub reviewed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The added registry it comes from. Absent for what ships with WordPerch."
    )]
    pub registry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The vendor's program an AI plugin needs")]
    pub program: Option<MarketplaceProgram>,
    pub state: MarketplaceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Why it is blocked, unavailable or not working, in plain words"
    )]
    pub problem: Option<String>,
    #[wire(description = "What this version asks for beyond the installed one. The owner has to allow it.")]
    pub asks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Present while it installs, and after an install that stopped"
    )]
    pub progress: Option<MarketplaceProgress>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "A plugin something here needs that isn't running. GET: not installed; the marketplace item of this ID says what it asks for."
)]
pub struct PluginNeed {
    pub id: String,
    pub name: String,
    pub state: MarketplaceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceProgram {
    pub id: String,
    pub name: String,
    pub vendor: String,
    #[wire(description = "The vendor's terms. Get sends this address back once the owner accepts them.")]
    pub terms: String,
    #[wire(description = "Whether the owner already accepted these terms")]
    pub accepted: bool,
    #[wire(description = "The provider to connect once it is ready, as /me/ai names it")]
    pub provider: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub installed: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MarketplaceCategory {
    Ai,
    Voices,
    Libraries,
    BookDetails,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[wire(
    description = "STOPPED: an install that failed or was cancelled, which Get starts again. OFF: installed and turned off."
)]
pub enum MarketplaceState {
    Get,
    Installing,
    Stopped,
    Installed,
    Update,
    NeedsApproval,
    NeedsSettings,
    Off,
    Failed,
    Blocked,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceProgress {
    pub steps: Vec<MarketplaceStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        format = "int64",
        description = "Bytes downloaded so far, while it downloads"
    )]
    pub received: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        format = "int64",
        description = "Left out until the vendor says how large the download is"
    )]
    pub total: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Why it stopped, in plain words")]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceStep {
    pub step: MarketplaceStepName,
    pub state: MarketplaceStepState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MarketplaceStepName {
    Plugin,
    Download,
    Prepare,
    Check,
    SignIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MarketplaceStepState {
    Waiting,
    Now,
    Done,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarketplaceGet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub receipt: Option<String>,
    #[wire(description = "The version the owner saw")]
    #[wire(max_length = 60)]
    pub version: String,
    #[wire(description = "The permissions the owner saw and allows")]
    #[wire(max_items = 50)]
    pub permissions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 40, description = "The added registry the item came from")]
    pub registry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 300,
        description = "The vendor terms the owner accepted. Needed for an AI program, and must be its current ones."
    )]
    pub terms: Option<String>,
    #[serde(default)]
    #[wire(description = "The owner saw what this version newly asks for and allows it")]
    pub allow: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginUpdates {
    #[wire(description = "Whether reviewed plugins and AI programs update themselves while nobody reads or chats")]
    pub automatic: bool,
    pub available: Vec<PluginUpdate>,
    #[wire(description = "Newest first")]
    pub recent: Vec<PluginChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub release: Option<MarketplaceRelease>,
    pub kind: PluginUpdateKind,
    #[wire(description = "The plugin, or the AI program")]
    pub id: String,
    pub name: String,
    pub icon: String,
    #[wire(description = "The version in use")]
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub registry: Option<String>,
    pub permissions: Vec<String>,
    #[wire(description = "What it newly asks for. The version in use keeps working until the owner allows it.")]
    pub asks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The vendor's new terms, when they changed")]
    pub terms: Option<String>,
    #[wire(description = "Whether it may install itself when automatic updates are on")]
    pub automatic: bool,
    #[wire(description = "The owner went back from this version, so it never installs itself")]
    pub rejected: bool,
    #[wire(description = "The owner chose Not now")]
    pub later: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Present while it installs, and after a try that failed")]
    pub progress: Option<MarketplaceProgress>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PluginUpdateKind {
    Plugin,
    Program,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginChange {
    pub kind: PluginUpdateKind,
    pub id: String,
    pub name: String,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub from: Option<String>,
    pub to: String,
    pub how: PluginChangeHow,
    #[wire(format = "int64")]
    pub at: i64,
    #[wire(description = "Whether Go back returns to the version before this one")]
    pub can_go_back: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PluginChangeHow {
    Owner,
    Automatic,
    WentBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginUpdatesChange {
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginUpdateLater {
    #[wire(max_length = 60)]
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginUpdatesStarted {
    #[wire(description = "What was updated or is being updated now")]
    pub started: Vec<String>,
    #[wire(description = "What couldn't be updated, and why. The version in use kept working.")]
    pub failed: Vec<PluginUpdateFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginUpdateFailure {
    pub id: String,
    pub name: String,
    pub problem: String,
}
