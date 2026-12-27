use crate::Hosts;
use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub per_task: Option<i64>,
    #[serde(default)]
    pub daily: Option<i64>,
    #[serde(default)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spend {
    pub provider: String,
    pub currency: String,
    pub spent: i64,
    pub per_task: i64,
    pub daily: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consent {
    pub provider: String,
    pub per_task: Option<i64>,
    pub daily: Option<i64>,
    pub currency: String,
    pub accepted_at: i64,
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Terms {
    pub provider: String,
    pub label: &'static str,
    pub recipients: &'static [&'static str],
    pub data_handling: &'static str,
    pub cost: &'static str,
    pub keys_page: &'static str,
    pub metered: bool,
    pub limits_page: Option<&'static str>,
    pub currency: &'static str,
    pub defaults: Bounds,
    pub consent: Option<Consent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub per_task: i64,
    pub daily: i64,
}

impl Bounds {
    pub fn valid(self) -> bool {
        self.per_task > 0
            && self.daily > 0
            && self.per_task <= self.daily
            && self.daily <= MAXIMUM.daily
            && self.per_task <= MAXIMUM.per_task
    }
}

pub const MAXIMUM: Bounds = Bounds {
    per_task: 1_000_000,
    daily: 10_000_000,
};

pub trait ConsentsCalls<D: Db, I: Hosts<D>> {
    fn accept(db: &D::Conn, reader: &str, provider: &str, change: &Change, now: i64) -> Result<Consent, D::Failure>;
    fn terms(db: &D::Conn, reader: &str, provider: &str, language: Language) -> Result<Terms, D::Failure>;
    fn withdraw(db: &D::Conn, reader: &str, provider: &str) -> Result<(), D::Failure>;
}
