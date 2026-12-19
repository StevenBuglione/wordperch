use crate::preferences::Preferences;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Obj;
use crate::tasks::wire::Wire;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    pub service: String,
    pub destination: String,
    pub tasks: Vec<String>,
    pub status: String,
    pub billing: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the model's features, as the menu lists them"
)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub hint: Option<String>,
    pub description: Option<String>,
    pub context: Option<i32>,
    pub reasoning: bool,
    pub tools: bool,
    pub vision: bool,
    pub free: bool,
    pub price: Option<String>,
    pub section: Option<String>,
}

impl Model {
    pub fn named(id: &str, label: &str, free: bool, section: Option<&str>) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            hint: None,
            description: None,
            context: None,
            reasoning: false,
            tools: false,
            vision: false,
            free,
            price: None,
            section: section.map(str::to_owned),
        }
    }
}

impl Wire for Model {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("label", self.label.as_str())
            .opt("hint", self.hint.as_deref())
            .opt("description", self.description.as_deref())
            .opt("context", self.context)
            .def("reasoning", self.reasoning, !self.reasoning)
            .def("tools", self.tools, !self.tools)
            .def("vision", self.vision, !self.vision)
            .def("free", self.free, !self.free)
            .opt("price", self.price.as_deref())
            .opt("section", self.section.as_deref())
            .done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Favorites {
    #[serde(default)]
    pub favorites: Vec<ModelChoice>,
}

impl Wire for Favorites {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode).list("favorites", &self.favorites, mode).done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Models {
    pub accounts: Vec<ModelAccount>,
    pub defaults: Vec<(String, ModelChoice)>,
    pub favorites: Vec<ModelChoice>,
    pub recent: Vec<ModelChoice>,
}

impl Wire for Models {
    fn wire(&self, mode: Mode) -> Value {
        let defaults: serde_json::Map<String, Value> =
            self.defaults.iter().map(|(m, c)| (m.clone(), c.wire(mode))).collect();
        Obj::new(mode)
            .list("accounts", &self.accounts, mode)
            .def("defaults", Value::Object(defaults), self.defaults.is_empty())
            .list("favorites", &self.favorites, mode)
            .list("recent", &self.recent, mode)
            .done()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Inputs<'a> {
    pub options: &'a [ModelOption],
    pub settings: Option<&'a Preferences>,
    pub automatic: Option<&'a str>,
    pub chosen: &'a [(String, ModelChoice)],
    pub recent: &'a [ModelChoice],
    pub choosers: &'a [String],
    pub listed: Option<&'a HashMap<String, Vec<Model>>>,
    pub open_router: &'a [Model],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelAccount {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub monogram: String,
    pub account: Option<String>,
    pub cost_line: String,
    pub privacy_line: String,
    pub free: bool,
    pub models: Vec<Model>,
}

impl Wire for ModelAccount {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("provider", self.provider.as_str())
            .put("label", self.label.as_str())
            .put("monogram", self.monogram.as_str())
            .opt("account", self.account.as_deref())
            .put("costLine", self.cost_line.as_str())
            .put("privacyLine", self.privacy_line.as_str())
            .def("free", self.free, !self.free)
            .list("models", &self.models, mode)
            .done()
    }
}
