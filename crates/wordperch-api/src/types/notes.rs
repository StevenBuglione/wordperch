//! Wire types first used by the `notes` routes.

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
pub struct AcceptSuggestions {
    pub operation: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePlace {
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteRestore {
    pub revision: i64,
    pub expected_revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteRevision {
    pub revision: i64,
    pub body: String,
    pub quote: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub reason: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub current: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub merged: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteRevisions {
    pub revisions: Vec<NoteRevision>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteSearchHit {
    pub note_id: String,
    pub edition_id: String,
    pub href: String,
    pub question: String,
    pub quote: String,
    pub reflection: String,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteSuggestion {
    pub id: String,
    pub kind: String,
    pub book_id: String,
    pub note: ReaderNote,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub other: Option<ReaderNote>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub value: Option<String>,
    pub after: ReaderNote,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteSuggestions {
    pub suggestions: Vec<NoteSuggestion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderNoteChange {
    #[wire(max_length = 8000)]
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionsAccepted {
    pub accepted: Vec<String>,
    pub changed: Vec<ReaderNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub removed: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub stale: Option<Vec<String>>,
}
