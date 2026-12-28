use crate::wire::{Registry, Wire};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderSource {
    pub directory: String,
    pub writable: bool,
    #[wire(nullable)]
    pub connection: Option<String>,
    #[wire(nullable)]
    pub failure: Option<String>,
    #[wire(nullable)]
    pub scanned_at: Option<i64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderUpload {
    pub name: String,
    pub stamp: String,
    pub bytes: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderFile {
    pub name: String,
    pub stamp: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderScan {
    pub found: i64,
    pub indexed: i64,
    pub unchanged: i64,
    pub removed: i64,
    pub remaining: i64,
    pub refused: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderMetadata {
    pub title: String,
    pub authors: Vec<String>,
    #[wire(nullable)]
    pub series: Option<String>,
    #[wire(nullable)]
    pub language: Option<String>,
    #[wire(nullable)]
    pub publisher: Option<String>,
    #[wire(nullable)]
    pub isbn: Option<String>,
    #[wire(nullable)]
    pub cover: Option<String>,
    pub words: i64,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifiers: Option<Vec<FolderIdentifier>>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderIdentifier {
    pub kind: String,
    pub value: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderEntry {
    pub id: String,
    pub path: String,
    pub digest: String,
    pub metadata: FolderMetadata,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether someone changed the title, the authors or the series by hand. An older server leaves it out."
    )]
    pub corrected: Option<bool>,
    pub added_at: i64,
    pub changed_at: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderEdit {
    pub title: String,
    pub authors: Vec<String>,
    #[wire(nullable)]
    pub series: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderPatch {
    #[wire(nullable)]
    pub correction: Option<FolderEdit>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderDone {
    pub ok: bool,
}

pub(super) fn register(registry: &mut Registry) {
    registry.include::<FolderSource>();
    registry.include::<FolderUpload>();
    registry.include::<FolderFile>();
    registry.include::<FolderScan>();
    registry.include::<FolderIdentifier>();
    registry.include::<FolderMetadata>();
    registry.include::<FolderEntry>();
    registry.include::<FolderEdit>();
    registry.include::<FolderPatch>();
    registry.include::<FolderDone>();
}
