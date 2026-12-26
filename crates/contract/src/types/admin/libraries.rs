use serde::{Deserialize, Serialize};

use crate::types::{PluginNeed, SetupFound};
use crate::wire::Wire;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The plugin it needs, while that isn't running. Its books, progress and accounts are kept."
    )]
    pub plugin: Option<PluginNeed>,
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

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct LibraryConfiguration {
    #[wire(format = "uri")]
    pub origin: String,
    pub auth_key: String,
}

impl std::fmt::Debug for LibraryConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryConfiguration").finish_non_exhaustive()
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The plugin to install or turn on before a library of this kind can be added"
    )]
    pub plugin: Option<PluginNeed>,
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MatchBook {
    pub work: String,
    pub title: String,
    #[wire(description = "The library of the work's first entry, in the owner's order.")]
    pub library: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub writers: Option<Vec<String>>,
    #[wire(description = "True when it is a recording without a text.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recording: Option<bool>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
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

impl std::fmt::Debug for NewLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewLibrary").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SourceReplacementInput {
    #[wire(format = "uuid")]
    pub review_id: String,
    pub auth_key: String,
}

impl std::fmt::Debug for SourceReplacementInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceReplacementInput").finish_non_exhaustive()
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Group these works while keeping both originals. Omit to mark them as different."
    )]
    pub same: Option<bool>,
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
