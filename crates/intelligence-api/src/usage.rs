use crate::consents;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resolution {
    pub not_charged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub day: i64,
    pub month: i64,
    pub limits: Limits,
    pub uncertain: i64,
    pub costs: Vec<Cost>,
    pub unpriced: i64,
    pub spend: Vec<consents::Spend>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Privacy {
    pub revision: i64,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Limits {
    pub daily: Option<i64>,
    pub monthly: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cost {
    pub currency: String,
    pub amount: i64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub id: String,
    pub task: String,
    pub model: String,
    pub destination: String,
    pub state: String,
    pub time: i64,
    pub provider: Option<String>,
    pub charge: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cost: Option<i64>,
    pub currency: Option<String>,
    pub requested_model: Option<String>,
    pub resolution: Option<String>,
    pub compares: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReaderUsage {
    pub reader: String,
    pub name: String,
    pub usage: Summary,
}
