//! Wire types first used by the `pairings` routes.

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
pub struct DisplayApproval {
    #[wire(pattern = "^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$")]
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(schema = r##"{"$ref": "#/components/schemas/DisplayDevice"}"##)]
pub struct DisplayCandidate(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayCode {
    #[wire(format = "uuid")]
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayDevice {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    /// What the owner lets this TV's reader do. Only in the TV's own GET /api/v2/display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub permissions: Option<ReaderPermissions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayExchange {
    #[wire(min_length = 43, max_length = 43)]
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayRequest {
    #[wire(max_length = 64)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub api_major: Option<i64>,
}
