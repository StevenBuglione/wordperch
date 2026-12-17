//! Wire types first used by the `setup` routes.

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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaimRequest {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub code: String,
    #[wire(min_length = 1, max_length = 80)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub state: SetupStatusState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SetupStatusState {
    #[serde(rename = "claim_required")]
    ClaimRequired,
    #[serde(rename = "owner_exists")]
    OwnerExists,
    #[serde(rename = "owner_ready")]
    OwnerReady,
}
