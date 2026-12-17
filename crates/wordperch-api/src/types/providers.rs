//! Wire types first used by the `providers` routes.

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
pub struct ProviderDescriptor {
    pub id: String,
    #[wire(schema = r#"{"enum": ["local_ollama", "official_codex_cli", "synthetic_fake"]}"#)]
    pub kind: serde_json::Value,
    #[wire(schema = r#"{"enum": ["local", "remote"]}"#)]
    pub destination: serde_json::Value,
    pub model: String,
    pub profile: String,
    pub ready: bool,
    pub tasks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub granted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub can_schedule: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
}
