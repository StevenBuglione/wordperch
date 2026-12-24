use crate::wire::Wire;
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
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderEntry {
    pub id: String,
    pub path: String,
    pub digest: String,
    pub metadata: FolderMetadata,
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

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<FolderSource>();
    registry.include::<FolderUpload>();
    registry.include::<FolderFile>();
    registry.include::<FolderScan>();
    registry.include::<FolderMetadata>();
    registry.include::<FolderEntry>();
    registry.include::<FolderEdit>();
    registry.include::<FolderPatch>();
    registry.include::<FolderDone>();
}
