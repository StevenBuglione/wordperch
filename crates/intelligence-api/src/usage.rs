use crate::Hosts;
use crate::config::Config;
use crate::consents;
use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;

pub const NOTES_A_DAY: i64 = 6;
pub const PLACES_A_DAY: i64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resting {
    Daily,
    Plan,
}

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

pub trait UsageCalls<D: Db, I: Hosts<D>> {
    fn answering(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn find(db: &D::Conn, reader: &str, id: &str) -> Result<Option<Receipt>, D::Failure>;
    fn readers<C: Config<D>>(db: &D::Conn, now: i64) -> Result<Vec<ReaderUsage>, D::Failure>;
    fn reconcilable(db: &D::Conn, reader: &str, id: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn resolve(db: &D::Conn, reader: &str, id: &str, not_charged: bool) -> Result<Receipt, D::Failure>;
    fn resting<C: Config<D>>(db: &D::Conn, reader: &str, now: i64) -> Result<Option<Resting>, D::Failure>;
    fn may_place<C: Config<D>>(db: &D::Conn, reader: &str, now: i64) -> Result<bool, D::Failure>;
    fn set_aside(db: &D::Conn, reader: &str, book: &str, heading: &str) -> Result<Option<i64>, D::Failure>;
    fn postponed(problem: &str) -> bool;
    fn set_privacy(db: &D::Conn, reader: &str, book: &str, change: &Privacy) -> Result<Privacy, D::Failure>;
    fn summary<C: Config<D>>(db: &D::Conn, reader: &str, now: i64) -> Result<Summary, D::Failure>;
    fn usage(db: &D::Conn, reader: &str, now: i64) -> Result<Vec<Receipt>, D::Failure>;
}
