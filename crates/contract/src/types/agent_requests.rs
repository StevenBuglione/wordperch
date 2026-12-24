use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentAsk {
    #[wire(description = "What the admin sees, such as Agent on study")]
    #[wire(min_length = 1, max_length = 60)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentOffer {
    #[wire(format = "uuid")]
    pub id: String,
    #[wire(description = "Eight letters and digits an admin scans or types in the app")]
    pub code: String,
    #[wire(description = "Held by the agent alone, to fetch its key")]
    pub proof: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentExchange {
    #[wire(min_length = 43, max_length = 43)]
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentCode {
    #[wire(pattern = "^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$")]
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentRequest {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AgentApproval {
    #[wire(pattern = "^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$")]
    pub code: String,
    #[wire(minimum = 1, maximum = 90)]
    pub expires_in_days: i64,
}
