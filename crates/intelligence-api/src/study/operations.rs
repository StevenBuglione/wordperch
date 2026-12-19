use crate::rules::study::StudyPage;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Obj;
use crate::tasks::wire::Wire;
use serde_json::Value;

pub const STALE: &str = "intelligence_conflict";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudyCost {
    pub currency: Option<String>,
    pub estimate: Option<i64>,
    pub ceiling: Option<i64>,
    pub free: bool,
}

impl Wire for StudyCost {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .opt("currency", self.currency.as_deref())
            .opt("estimate", self.estimate)
            .opt("ceiling", self.ceiling)
            .def("free", self.free, !self.free)
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub choice: crate::gate::Choice,
    pub payer: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub preview: StudyPage,
    pub edition: String,
    pub proof: String,
    pub account: Option<Account>,
    pub dispatch: bool,
    pub comparison_allowed: bool,
    pub cost: Option<StudyCost>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Save {
    pub operation_id: String,
    pub block: i32,
    pub format: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Run {
    pub operation_id: String,
    pub preparation_id: String,
    #[serde(default)]
    pub confirmation: Option<String>,
}
