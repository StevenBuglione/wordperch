//! Wire types first used by the `assistant` routes.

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
pub struct AssistantActionReceipt {
    pub action: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub applied_wpm: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chosen_series_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chosen_edition_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chosen_href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub presentation_revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cancelled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AssistantCandidateOption {
    pub option_id: String,
    pub ordinal: i64,
    pub label: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub requested_wpm: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AssistantCitation {
    pub edition_id: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AssistantTurnRequest {
    pub query: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub offset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub screen_revision: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub target_display_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pending_turn_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub temporary_chapter_href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub assistant_name: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub available_candidates: Option<Vec<AssistantCandidateOption>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AssistantTurnResponse {
    pub turn_id: String,
    pub assistant_name: String,
    pub intent: String,
    pub reply: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub citations: Option<Vec<AssistantCitation>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub receipt: Option<AssistantActionReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pending_options: Option<Vec<AssistantCandidateOption>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub pending_expires_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub used_temporary_chapter: Option<String>,
}
