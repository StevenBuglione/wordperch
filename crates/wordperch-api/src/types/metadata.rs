//! Wire types first used by the `metadata` routes.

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
pub struct CreateMetadataBatchRequest {
    #[wire(format = "uuid")]
    pub operation_id: String,
    pub items: Vec<MetadataSelectionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recipe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["private", "shared"]}"#)]
    pub visibility: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub consent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub remote_consent: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CreateMetadataScheduleRequest {
    pub items: Vec<MetadataSelectionItem>,
    #[wire(schema = r#"{"enum": ["once", "daily", "weekly"]}"#)]
    pub rule: serde_json::Value,
    pub local_time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub day_of_week: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub run_at_utc: Option<i64>,
    pub zone_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub recipe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["private", "shared"]}"#)]
    pub visibility: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub consent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub remote_consent: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DeletedScheduleView {
    #[wire(format = "uuid")]
    pub id: String,
    pub deleted: bool,
    pub active_jobs: Vec<MetadataJobSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataBatchList {
    pub batches: Vec<MetadataBatchStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataBatchStatus {
    #[wire(format = "uuid")]
    pub id: String,
    pub recipe: String,
    pub language: String,
    #[wire(schema = r#"{"enum": ["private", "shared"]}"#)]
    pub visibility: serde_json::Value,
    pub provider_profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub schedule_id: Option<String>,
    pub completed: i64,
    pub partial: i64,
    pub blocked: i64,
    pub pending: i64,
    pub failed: i64,
    pub cancelled: i64,
    pub jobs: Vec<MetadataJobSummary>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataExportRequest {
    pub edition_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["filtered", "curated-full"]}"#)]
    pub mode: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, schema = r#"{"enum": ["private", "shared"]}"#)]
    pub audience: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reveal_spoilers: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataImportSummary {
    pub dry_run: bool,
    pub bundle_sha256: String,
    pub create: i64,
    pub merge: i64,
    pub conflict: i64,
    pub protected: i64,
    pub skipped: i64,
    pub unbound: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub unbound_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataJobSummary {
    #[wire(format = "uuid")]
    pub id: String,
    #[wire(format = "uuid")]
    pub batch_id: String,
    pub series_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub edition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pinned_source_sha256: Option<String>,
    pub recipe: String,
    pub language: String,
    #[wire(schema = r#"{"enum": ["private", "shared"]}"#)]
    pub visibility: serde_json::Value,
    pub provider_profile: String,
    #[wire(schema = r#"{"enum": ["queued", "running", "succeeded", "partial", "blocked", "failed", "cancelled"]}"#)]
    pub state: serde_json::Value,
    pub attempt: i64,
    pub completed_stages: i64,
    pub total_stages: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataScheduleView {
    #[wire(format = "uuid")]
    pub id: String,
    pub etag: String,
    #[wire(schema = r#"{"enum": ["once", "daily", "weekly"]}"#)]
    pub rule: serde_json::Value,
    pub local_time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub day_of_week: Option<i64>,
    pub zone_id: String,
    pub recipe: String,
    pub language: String,
    #[wire(schema = r#"{"enum": ["private", "shared"]}"#)]
    pub visibility: serde_json::Value,
    pub provider_profile: String,
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub next_run_utc: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub next_run_local: Option<String>,
    pub skipped_missed_count: i64,
    pub items: Vec<MetadataSelectionItem>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MetadataSelectionItem {
    pub series_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub edition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pinned_source_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMetadataScheduleRequest {
    pub etag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub day_of_week: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub zone_id: Option<String>,
}
