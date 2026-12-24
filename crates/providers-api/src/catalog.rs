use std::future::Future;
use std::pin::Pin;

pub type Fetch = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;

pub const CHATGPT_CHOOSES: &str = "ChatGPT's choice";

pub fn shown(model: &str) -> &str {
    match model {
        "Codex" | "Codex's choice" => CHATGPT_CHOOSES,
        named => named,
    }
}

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

pub fn on_plan(charge: &str) -> bool {
    charge == "allowance" || charge.ends_with("-plan")
}

pub fn account_of(charge: &str) -> &'static str {
    match charge {
        plan if on_plan(plan) => "your plan",
        "none" => "your account",
        _ => "your key",
    }
}
