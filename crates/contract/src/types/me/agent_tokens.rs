use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentActivity {
    pub tool: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    pub summary: String,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentToken {
    pub id: String,
    pub label: String,
    #[wire(description = "The token's last four characters")]
    pub hint: String,
    #[wire(description = "The agent may add notes and bookmarks")]
    pub allow_changes: bool,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    #[wire(description = "Every change made with this token")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub changes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<AgentActivity>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenChange {
    pub allow_changes: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenCreated {
    pub token: AgentToken,
    #[wire(description = "Shown once; never stored or returned again")]
    #[wire(pattern = "^wpa_[A-Za-z0-9_-]{43}$")]
    pub secret: String,
}

impl std::fmt::Debug for AgentTokenCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentTokenCreated").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub allow_changes: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenList {
    pub tokens: Vec<AgentToken>,
}
