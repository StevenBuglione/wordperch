use crate::Hosts;
use crate::preferences::Preferences;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::Mode;
use crate::tasks::wire::Obj;
use crate::tasks::wire::Wire;
use crate::threads::ACCOUNT_PREFIX;
use crate::threads::ANSWERED;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use wordperch_core::db::Db;
use wordperch_core::utf16;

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

pub fn of(inputs: &Inputs<'_>) -> Models {
    let default_settings = Preferences::default();
    let settings = inputs.settings.unwrap_or(&default_settings);
    let accounts: Vec<ModelAccount> = inputs
        .options
        .iter()
        .filter(|o| o.id.starts_with(ACCOUNT_PREFIX))
        .map(|o| {
            let listed = inputs.listed.and_then(|l| l.get(&o.id)).filter(|l| !l.is_empty());
            if inputs.choosers.contains(&o.id) {
                open_router_account(o, settings, inputs.open_router)
            } else if let Some(listed) = listed {
                listed_account(o, listed)
            } else {
                account(o)
            }
        })
        .collect();
    let usable = |choice: &ModelChoice| -> Option<ModelChoice> {
        let account = accounts.iter().find(|a| a.id == choice.account)?;
        let known = choice
            .model
            .as_ref()
            .is_none_or(|m| account.models.iter().any(|x| &x.id == m && x.hint.is_none()));
        Some(if known {
            choice.clone()
        } else {
            ModelChoice::account(choice.account.clone())
        })
    };
    let has = |id: &str| accounts.iter().any(|a| a.id == id);
    let fallback = Some(settings.default_model.as_str())
        .filter(|d| has(d))
        .or(inputs.automatic.filter(|a| has(a)))
        .or_else(|| {
            accounts
                .iter()
                .find(|a| a.models.iter().any(|m| m.hint.is_none()))
                .map(|a| a.id.as_str())
        })
        .map(ModelChoice::account);
    let ready = |choice: &ModelChoice| {
        let account = accounts.iter().find(|a| a.id == choice.account);
        account.is_some_and(|a| a.models.iter().any(|m| m.hint.is_none()))
    };
    let last = inputs
        .chosen
        .iter()
        .map(|(_, c)| c)
        .filter(|c| ready(c))
        .find_map(usable);
    let default = last.or(fallback);
    let defaults = ANSWERED
        .iter()
        .filter_map(|mode| default.clone().map(|c| ((*mode).to_owned(), c)))
        .collect();
    let favorites = settings
        .chat_favorites
        .iter()
        .filter(|f| usable(f).as_ref() == Some(*f))
        .cloned()
        .collect();
    let mut recent: Vec<ModelChoice> = Vec::new();
    for r in inputs.recent {
        if usable(r).as_ref() == Some(r) && r.model.is_some() && !recent.contains(r) && recent.len() < 5 {
            recent.push(r.clone());
        }
    }
    Models {
        accounts,
        defaults,
        favorites,
        recent,
    }
}

fn listed_account(option: &ModelOption, listed: &[Model]) -> ModelAccount {
    let mut a = account(option);
    let why = a.models.first().and_then(|m| m.hint.clone());
    a.models = listed
        .iter()
        .map(|m| {
            if why.is_none() {
                m.clone()
            } else {
                Model {
                    hint: why.clone(),
                    ..m.clone()
                }
            }
        })
        .collect();
    a
}

pub fn open_router_account(option: &ModelOption, settings: &Preferences, listed: &[Model]) -> ModelAccount {
    let free_only = settings.open_router_free_only;
    let own = settings
        .open_router_free_model
        .clone()
        .filter(|m| m.ends_with(":free"))
        .unwrap_or_else(|| option.label.clone());
    let current = if free_only {
        own.clone()
    } else {
        own.strip_suffix(":free").unwrap_or(&own).to_owned()
    };
    let unavailable = hint(&option.status);
    let first = listed.iter().find(|m| m.id == current).cloned().unwrap_or_else(|| {
        let free = current.ends_with(":free");
        let after = current.split_once('/').map_or(current.as_str(), |(_, rest)| rest);
        Model::named(
            &current,
            after.strip_suffix(":free").unwrap_or(after),
            free,
            Some(if free { "free" } else { "paid" }),
        )
    });
    let models = std::iter::once(first)
        .chain(listed.iter().filter(|m| m.id != current).cloned())
        .map(|m| {
            let why = unavailable
                .clone()
                .or_else(|| (free_only && !m.free).then(|| PAID_OFF.to_owned()));
            Model { hint: why, ..m }
        })
        .collect();
    ModelAccount {
        id: option.id.clone(),
        provider: "openrouter".into(),
        label: option.service.clone(),
        monogram: monogram(&option.service),
        account: (!free_only).then(|| account_of(&option.billing).to_owned()),
        cost_line: if free_only {
            "Free models only: no cost"
        } else {
            "Paid models use your key's credits"
        }
        .into(),
        privacy_line: if free_only {
            "Free models may keep what's sent"
        } else {
            "Paid models keep nothing; free ones may keep what's sent"
        }
        .into(),
        free: free_only,
        models,
    }
}

pub fn account(option: &ModelOption) -> ModelAccount {
    let free = option.label.ends_with(":free");
    let provider = option.destination.to_lowercase();
    let service = &option.service;
    let cost_line = if free || option.billing == "none" {
        "No cost"
    } else if on_plan(&option.billing) {
        "Uses your plan's limits"
    } else {
        "Uses your key's credits"
    };
    let privacy_line = if free {
        "Free models may keep what's sent".to_owned()
    } else {
        format!("Sent to {} under your account's settings", destination(&provider))
    };
    let model = Model {
        hint: hint(&option.status),
        ..Model::named(
            &option.label,
            shown(option.label.strip_suffix(":free").unwrap_or(&option.label)),
            free,
            free.then_some("free"),
        )
    };
    ModelAccount {
        id: option.id.clone(),
        provider,
        label: if free {
            format!("Free · {service}")
        } else {
            service.clone()
        },
        monogram: monogram(service),
        account: (!free).then(|| account_of(&option.billing).to_owned()),
        cost_line: cost_line.to_owned(),
        privacy_line,
        free,
        models: vec![model],
    }
}

pub const PAID_OFF: &str = "Turn off Free models only in Settings to use paid models";

pub fn hint(status: &str) -> Option<String> {
    match status {
        "ready" => None,
        "needs_sign_in" => Some("Sign in again in Settings".into()),
        _ => Some("Not reachable now".into()),
    }
}

pub fn monogram(service: &str) -> String {
    utf16::take(service, 1).to_uppercase()
}

fn on_plan(charge: &str) -> bool {
    charge == "allowance" || charge.ends_with("-plan")
}

pub fn account_of(charge: &str) -> &'static str {
    match charge {
        plan if on_plan(plan) => "your plan",
        "none" => "your account",
        _ => "your key",
    }
}

pub fn destination(recipient: &str) -> String {
    match recipient.to_lowercase().as_str() {
        "anthropic" => "Anthropic".into(),
        "openai" => "OpenAI".into(),
        "openrouter" => "OpenRouter".into(),
        "local" => "your server".into(),
        _ => capitalized(recipient),
    }
}

pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

pub trait OpenRouterList<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn all(&self) -> impl Future<Output = Option<Vec<Model>>> + Send;
}
