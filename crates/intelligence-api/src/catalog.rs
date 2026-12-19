use crate::tasks::model::ModelChoice;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Obj;
use crate::tasks::wire::Wire;
use serde_json::Value;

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
