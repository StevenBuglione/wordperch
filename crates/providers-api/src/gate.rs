use std::future::Future;
use std::pin::Pin;

use serde::Deserialize;
use wordperch_core::db::Db;

use crate::task::{TaskRequest, TaskResult};

fn known_label<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let label = String::deserialize(from)?;
    Ok(if label == "ChatGPT plan with Codex" {
        "ChatGPT".to_owned()
    } else {
        label
    })
}

fn known_model<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let model = Option::<String>::deserialize(from)?;
    Ok(model.map(|model| crate::catalog::shown(&model).to_owned()))
}

fn known_carrier<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let via = Option::<String>::deserialize(from)?;
    Ok(via.filter(|via| via != "OpenCode"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub used: u8,
    #[serde(default)]
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProvider {
    pub id: String,
    #[serde(deserialize_with = "known_label")]
    pub label: String,
    pub monogram: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default, deserialize_with = "known_model")]
    pub model: Option<String>,
    #[serde(default, deserialize_with = "known_carrier")]
    pub via: Option<String>,
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub plan: Option<Plan>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_units: Option<i64>,
    pub output_units: Option<i64>,
    pub cost: Option<i64>,
    pub currency: Option<String>,
    pub estimated: bool,
    pub reference: Option<String>,
    pub model: Option<String>,
    pub plan: Option<Plan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub charge: String,
    pub paid: bool,
    pub free_terms: bool,
    pub by_use: bool,
    pub provider: TaskProvider,
    pub recipient: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finished(Usage),
    Rejected(Usage),
    Reconciled(Usage),
    Refused,
    Unsent,
    Unknown,
}

pub trait Receipt<D: Db>: Send + Sync {
    fn sending(&self) -> Pin<Box<dyn Future<Output = Result<(), D::Failure>> + Send + '_>>;
    fn ceiling(&self) -> Option<i64>;
    fn reference(&self, id: &str);
    fn settle(&self, outcome: Outcome);
}

pub trait Account<D: Db>: Send + Sync {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt<D>,
    ) -> Pin<Box<dyn Future<Output = Result<TaskResult, D::Failure>> + Send + 'a>>;
}
