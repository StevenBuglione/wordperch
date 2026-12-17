//! Wire types first used by the `reader` routes.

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
pub struct LocalProviderStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
    pub enabled: bool,
    pub ready: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub can_schedule: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderCapabilities {
    pub can_browse: bool,
    pub can_read: bool,
    #[wire(schema = r#"{"type": ["string", "null"], "enum": ["no_library_grants", "download_denied", null]}"#)]
    pub reason: serde_json::Value,
}
