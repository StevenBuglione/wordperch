use serde::{Deserialize, Serialize};

use super::ReaderPermissions;
use crate::wire::Wire;

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayApproval {
    #[wire(pattern = "^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$")]
    pub code: String,
}

impl std::fmt::Debug for DisplayApproval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayApproval").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(schema = r##"{"$ref": "#/components/schemas/DisplayDevice"}"##)]
pub struct DisplayCandidate(pub serde_json::Value);

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayCode {
    #[wire(format = "uuid")]
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for DisplayCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayCode").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayDevice {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    #[wire(description = "What the owner lets this TV's reader do. Only in the TV's own GET /api/v2/display.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub permissions: Option<ReaderPermissions>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayExchange {
    #[wire(min_length = 43, max_length = 43)]
    pub proof: String,
}

impl std::fmt::Debug for DisplayExchange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayExchange").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayRequest {
    #[wire(max_length = 64)]
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub api_major: Option<i64>,
}
