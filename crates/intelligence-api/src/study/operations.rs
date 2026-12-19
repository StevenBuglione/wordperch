use crate::rules::study::StudyPage;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Obj;
use crate::tasks::wire::Wire;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub operation_id: String,
    pub preparation_id: String,
    pub expires_at: i64,
    pub task: String,
    pub recipient: String,
    pub model: Option<String>,
    pub destination: String,
    pub billing: String,
    pub through_chapter: Option<i32>,
    pub excerpts: usize,
    pub preview: Option<StudyPage>,
    pub model_id: Option<String>,
    pub supports_saving: bool,
    pub comparison_allowed: bool,
    pub compare_to: Option<String>,
    pub cost: Option<StudyCost>,
    pub confirmation: Option<String>,
}

impl Wire for Prepared {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("operationId", self.operation_id.as_str())
            .put("preparationId", self.preparation_id.as_str())
            .put("expiresAt", self.expires_at)
            .put("task", self.task.as_str())
            .put("recipient", self.recipient.as_str())
            .opt("model", self.model.as_deref())
            .put("destination", self.destination.as_str())
            .put("billing", self.billing.as_str())
            .opt("throughChapter", self.through_chapter)
            .def("excerpts", self.excerpts, self.excerpts == 0)
            .def("includesNoteBody", false, true)
            .def("needs", Value::Array(Vec::new()), true)
            .nested("preview", self.preview.as_ref(), mode)
            .opt("modelId", self.model_id.as_deref())
            .def("supportsSaving", self.supports_saving, !self.supports_saving)
            .opt("cachedModel", None::<Value>)
            .def("comparisonAllowed", self.comparison_allowed, !self.comparison_allowed)
            .opt("compareTo", self.compare_to.as_deref())
            .nested("cost", self.cost.as_ref(), mode)
            .opt("confirmation", self.confirmation.as_deref())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub operation: String,
    pub status: &'static str,
}

impl Wire for Status {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("operation", self.operation.as_str())
            .put("status", self.status)
            .done()
    }
}
