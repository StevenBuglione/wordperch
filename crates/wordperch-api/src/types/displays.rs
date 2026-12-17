//! Wire types first used by the `displays` routes.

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
pub struct DisplayPresentationView {
    pub display_id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    pub revision: i64,
    pub component_kind: String,
    pub title: String,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub draft_text: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub note_revision: Option<i64>,
    pub ack_revision: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PresentOnDisplayRequest {
    pub display_id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub component_kind: Option<String>,
    pub title: String,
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
    pub draft_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SaveDisplayDraftRequest {
    pub operation_id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub draft_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct UndoDisplayNoteRequest {
    pub expected_revision: i64,
    pub operation_id: String,
}
