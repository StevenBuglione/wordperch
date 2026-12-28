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
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_providers_api::PAID_BY_USE;
use wordperch_providers_api::catalog::on_plan;
pub use wordperch_providers_api::catalog::{CHATGPT_CHOOSES, Model, ModelOption, account_of, shown};
use wordperch_providers_api::terms::{chatgpt_chooses, claude_model};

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
    pub language: Language,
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
    pub by_use: bool,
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
            .def("byUse", self.by_use, !self.by_use)
            .list("models", &self.models, mode)
            .done()
    }
}

pub fn of(inputs: &Inputs<'_>) -> Models {
    let default_settings = Preferences::default();
    let settings = inputs.settings.unwrap_or(&default_settings);
    let language = inputs.language;
    let accounts: Vec<ModelAccount> = inputs
        .options
        .iter()
        .filter(|o| o.id.starts_with(ACCOUNT_PREFIX))
        .map(|o| {
            let listed = inputs.listed.and_then(|l| l.get(&o.id)).filter(|l| !l.is_empty());
            if inputs.choosers.contains(&o.id) {
                open_router_account(o, settings, inputs.open_router, language)
            } else if let Some(listed) = listed {
                listed_account(o, listed, language)
            } else {
                account(o, language)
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
    let picked = Some(settings.default_model.as_str()).filter(|d| d.starts_with(ACCOUNT_PREFIX));
    let fallback = picked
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
        .take(if picked.is_some() { 1 } else { usize::MAX })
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

fn described(model: &Model, language: Language) -> Option<String> {
    let said = model.description.as_deref()?;
    let ours = if said == chatgpt_chooses(Language::English) {
        Some(chatgpt_chooses(language))
    } else if Some(said) == claude_model(&model.id, Language::English) {
        claude_model(&model.id, language)
    } else {
        None
    };
    Some(ours.unwrap_or(said).to_owned())
}

fn labelled(label: &str, language: Language) -> &str {
    match shown(label) {
        CHATGPT_CHOOSES => language.pick(CHATGPT_CHOOSES, "Lo que elija ChatGPT"),
        named => named,
    }
}

fn paid_by(billing: &str, language: Language) -> String {
    let account = account_of(billing);
    let spanish = match account {
        "your plan" => "tu plan",
        "your account" => "tu cuenta",
        _ => "tu clave",
    };
    language.pick(account, spanish).to_owned()
}

fn listed_account(option: &ModelOption, listed: &[Model], language: Language) -> ModelAccount {
    let mut a = account(option, language);
    let why = a.models.first().and_then(|m| m.hint.clone());
    a.models = listed
        .iter()
        .map(|m| Model {
            label: labelled(&m.label, language).to_owned(),
            description: described(m, language),
            hint: why.clone().or_else(|| m.hint.clone()),
            ..m.clone()
        })
        .collect();
    a
}

pub fn open_router_account(
    option: &ModelOption,
    settings: &Preferences,
    listed: &[Model],
    language: Language,
) -> ModelAccount {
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
    let unavailable = hint(&option.status, language);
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
                .or_else(|| (free_only && !m.free).then(|| paid_off(language).to_owned()));
            Model { hint: why, ..m }
        })
        .collect();
    ModelAccount {
        id: option.id.clone(),
        provider: "openrouter".into(),
        label: option.service.clone(),
        monogram: monogram(&option.service),
        account: (!free_only).then(|| paid_by(&option.billing, language)),
        cost_line: if free_only {
            language.pick("Free models only: no cost", "Solo modelos gratuitos: sin coste")
        } else {
            language.pick(
                "Paid models use your key's credits",
                "Los modelos de pago usan los créditos de tu clave",
            )
        }
        .into(),
        privacy_line: if free_only {
            free_keeps(language)
        } else {
            language.pick(
                "Paid models keep nothing; free ones may keep what's sent",
                "Los de pago no guardan nada; los gratuitos pueden guardar lo que se envía",
            )
        }
        .into(),
        free: free_only,
        by_use: option.billing == PAID_BY_USE,
        models,
    }
}

pub fn account(option: &ModelOption, language: Language) -> ModelAccount {
    let free = option.label.ends_with(":free");
    let provider = option.destination.to_lowercase();
    let service = &option.service;
    let cost_line = if free || option.billing == "none" {
        language.pick("No cost", "Sin coste")
    } else if on_plan(&option.billing) {
        language.pick("Uses your plan's limits", "Usa los límites de tu plan")
    } else {
        language.pick("Uses your key's credits", "Usa los créditos de tu clave")
    };
    let privacy_line = if free {
        free_keeps(language).to_owned()
    } else {
        let to = destination(&provider);
        match language {
            Language::English => format!("Sent to {to} under your account's settings"),
            Language::Spanish => format!("Se envía a {to} según los ajustes de tu cuenta"),
        }
    };
    let model = Model {
        hint: hint(&option.status, language),
        ..Model::named(
            &option.label,
            labelled(option.label.strip_suffix(":free").unwrap_or(&option.label), language),
            free,
            free.then_some("free"),
        )
    };
    ModelAccount {
        id: option.id.clone(),
        provider,
        label: if free {
            format!("{} · {service}", language.pick("Free", "Gratis"))
        } else {
            service.clone()
        },
        monogram: monogram(service),
        account: (!free).then(|| paid_by(&option.billing, language)),
        cost_line: cost_line.to_owned(),
        privacy_line,
        free,
        by_use: option.billing == PAID_BY_USE,
        models: vec![model],
    }
}

pub const fn paid_off(language: Language) -> &'static str {
    match language {
        Language::English => "Turn off Free models only in Settings to use paid models",
        Language::Spanish => "Desactiva Solo modelos gratuitos en Ajustes para usar modelos de pago",
    }
}

fn free_keeps(language: Language) -> &'static str {
    language.pick(
        "Free models may keep what's sent",
        "Los modelos gratuitos pueden guardar lo que se envía",
    )
}

pub fn hint(status: &str, language: Language) -> Option<String> {
    let said = match status {
        "ready" => return None,
        "needs_sign_in" => language.pick("Sign in again in Settings", "Vuelve a iniciar sesión en Ajustes"),
        _ => language.pick("Not reachable now", "Ahora no se puede contactar"),
    };
    Some(said.to_owned())
}

pub fn monogram(service: &str) -> String {
    utf16::take(service, 1).to_uppercase()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_words_about_a_model_are_translated() {
        let told = |id: &str, said: &str| {
            let model = Model {
                description: Some(said.to_owned()),
                ..Model::named(id, id, false, None)
            };
            described(&model, Language::Spanish).unwrap()
        };
        assert_eq!(
            told("haiku", "Fastest, for quick questions."),
            "El más rápido, para preguntas breves."
        );
        assert_eq!(
            told("default", "ChatGPT picks the model for your plan."),
            "ChatGPT elige el modelo según tu plan."
        );
        assert_eq!(told("haiku", "The company's own words."), "The company's own words.");
    }
}
