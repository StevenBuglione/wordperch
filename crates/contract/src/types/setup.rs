use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaimRequest {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub code: String,
    #[wire(min_length = 1, max_length = 80)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Keep this owner session for 30 days instead of 8 hours.")]
    pub remember: Option<bool>,
}

impl std::fmt::Debug for ClaimRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClaimRequest").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub state: SetupStatusState,
    #[wire(
        description = "The command that makes a server code, run on the server's computer. Absent when the server can't tell how it was installed."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub code_command: Option<String>,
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

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<ClaimRequest>();
    registry.include::<SetupStatus>();
}
