use std::sync::{Arc, LazyLock};

use wordperch_core::language::Language;
use wordperch_store::{Error, Result};

use super::accounts::Entry;
use super::claude::{ClaudeModel, ClaudeProvider};
use super::codex::CodexProvider;
use super::plugged::PluggedProvider;
use super::readers::ReaderProviders;
use super::task::{Draft, StudyItem, TaskRequest, TaskResult};
use super::{BoxFuture, Declaration};
use crate::pattern::Pattern;
use wordperch_intelligence_api::tasks::model::TaskProvider;
use wordperch_providers_api::catalog::{self, Model, ModelOption, account_of};
use wordperch_providers_api::gate::{self, Receipt};
use wordperch_providers_api::routes::ACCOUNT_PREFIX;
use wordperch_providers_api::terms;

pub type AcceptsFn = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;
pub type ModelsFn = Arc<dyn Fn(&str) -> Vec<Model> + Send + Sync>;
pub type LearnFn = Arc<dyn Fn(&str) -> BoxFuture<'static, ()> + Send + Sync>;

const UNAVAILABLE: &str = "local_provider_unavailable";
pub const CODEX_DEFAULT_LABEL: &str = catalog::CHATGPT_CHOOSES;

static OPENROUTER_MODEL: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]{0,79}/[A-Za-z0-9][A-Za-z0-9_.:-]{0,119}$"));

#[derive(Clone)]
pub struct AccountRoute {
    pub entry: Entry,
    pub model: String,
    pub charge: &'static str,
    pub explains_plainly: bool,
    pub free_terms: bool,
    pub chooses_model: bool,
    accepts: AcceptsFn,
    models: ModelsFn,
    learn: LearnFn,
}

impl std::fmt::Debug for AccountRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AccountRoute({}, {})", self.entry.id, self.model)
    }
}

impl AccountRoute {
    pub fn id(&self) -> &str {
        &self.entry.id
    }

    pub fn choice_id(&self) -> String {
        format!("{ACCOUNT_PREFIX}{}", self.entry.id)
    }

    pub fn connections(&self) -> &Arc<ReaderProviders> {
        &self.entry.connections
    }

    pub fn declaration(&self) -> &Declaration {
        self.entry.connections.declaration()
    }

    pub fn tasks(&self) -> Vec<String> {
        self.declaration().task_names()
    }

    pub fn accepts(&self, reader: &str, model: &str) -> bool {
        (self.accepts)(reader, model)
    }

    pub fn models(&self, reader: &str) -> Vec<Model> {
        (self.models)(reader)
    }

    pub async fn learn_models(&self, reader: &str) {
        (self.learn)(reader).await;
    }

    pub fn free(&self) -> bool {
        self.model.ends_with(":free")
    }

    pub fn paid(&self) -> bool {
        self.declaration().payer != "local" && !self.free()
    }

    pub fn option(&self, state: &str) -> ModelOption {
        let declaration = self.declaration();
        let mut tasks = self.tasks();
        tasks.sort();
        ModelOption {
            id: self.choice_id(),
            label: self.model.clone(),
            service: declaration.label.to_string(),
            destination: declaration.recipient.to_string(),
            tasks,
            status: if state == "connected" { "ready" } else { state }.to_owned(),
            billing: declaration.payer.to_string(),
        }
    }

    fn shown(&self, reader: &str, model: &str) -> String {
        let listed = self.models(reader).into_iter().find(|m| m.id == model);
        listed.map_or_else(|| catalog::shown(model).to_owned(), |m| m.label)
    }

    pub fn provider(&self, reader: &str, model: &str) -> TaskProvider {
        let declared = self.declaration();
        let free = model.ends_with(":free");
        TaskProvider {
            id: self.choice_id(),
            label: if free {
                format!("Free · {}", declared.label)
            } else {
                declared.label.to_string()
            },
            monogram: declared.monogram.as_ref().map_or_else(
                || wordperch_core::utf16::take(&declared.label, 1).to_uppercase(),
                ToString::to_string,
            ),
            account: Some(account_of(self.charge).to_owned()),
            model: Some(self.shown(reader, model)),
            via: declared.via.as_ref().map(ToString::to_string),
            free,
            plan: None,
        }
    }

    pub fn gate(&self, reader: &str, model: &str) -> gate::Route {
        gate::Route {
            id: self.id().to_owned(),
            charge: self.charge.to_owned(),
            paid: self.paid(),
            free_terms: self.free_terms,
            by_use: self.declaration().payer == wordperch_providers_api::PAID_BY_USE && !model.ends_with(":free"),
            provider: self.provider(reader, model),
            recipient: self.declaration().recipient.to_string(),
        }
    }

    pub async fn run(
        &self,
        reader: &str,
        request: TaskRequest,
        receipt: &dyn Receipt<wordperch_store::Sqlite>,
    ) -> Result<TaskResult> {
        let connections = self.connections();
        let plain = self.explains_plainly
            && request.task == "explain"
            && !request.passages.is_empty()
            && request.study.as_ref().is_some_and(|study| {
                study.mode == "explain" && study.lens.as_deref().unwrap_or("meaning") == "meaning"
            });
        if !plain {
            return connections.run(reader, request, receipt).await;
        }
        let single = TaskRequest {
            model: request.model.clone(),
            locator: request.locator.clone(),
            language: request.language.clone(),
            on_reference: Arc::clone(&request.on_reference),
            max_cost: request.max_cost,
            ..TaskRequest::new(reader, "explain", vec![request.passages.join("\n\n")])
        };
        let result = connections.run(reader, single, receipt).await?;
        let Draft::Explanation { meaning, evidence } = result.draft else {
            return Err(Error::Failure(UNAVAILABLE));
        };
        let held = request.passages.iter().position(|p| p.contains(&evidence));
        let item = StudyItem {
            passage: held.map_or(0, |i| i64::try_from(i).unwrap_or(0)),
            kind: "Meaning".to_owned(),
            point: meaning,
            prompt: String::new(),
            quote: if held.is_some() { evidence } else { String::new() },
        };
        let draft =
            super::task::check(&request, Draft::StudySet(vec![item])).map_err(|_| Error::Failure(UNAVAILABLE))?;
        Ok(TaskResult {
            draft,
            usage: result.usage,
        })
    }
}

impl gate::Account<wordperch_store::Sqlite> for AccountRoute {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt<wordperch_store::Sqlite>,
    ) -> BoxFuture<'a, Result<TaskResult>> {
        Box::pin(Self::run(self, reader, request, receipt))
    }
}

fn route(entry: Entry, model: String, charge: &'static str) -> AccountRoute {
    AccountRoute {
        entry,
        model,
        charge,
        explains_plainly: false,
        free_terms: false,
        chooses_model: false,
        accepts: Arc::new(|_, _| false),
        models: Arc::new(|_| Vec::new()),
        learn: Arc::new(|_| Box::pin(async {})),
    }
}

fn model(id: &str, label: &str, description: Option<&str>) -> Model {
    Model {
        id: id.to_owned(),
        label: label.to_owned(),
        hint: None,
        description: description.map(str::to_owned),
        context: None,
        reasoning: false,
        tools: false,
        vision: false,
        free: false,
        price: None,
        section: None,
    }
}

fn listed(m: &wordperch_harness_api::Model) -> Model {
    Model {
        context: m.context.and_then(|size| i32::try_from(size).ok()),
        reasoning: m.reasoning,
        vision: m.images,
        ..model(&m.id, &m.label, m.about.as_deref())
    }
}

pub fn claude(entry: Entry, provider: &ClaudeProvider) -> AccountRoute {
    let (picks, menu, learning) = (provider.clone(), provider.clone(), provider.clone());
    AccountRoute {
        explains_plainly: true,
        chooses_model: true,
        accepts: Arc::new(move |reader, model| picks.choices(reader).iter().any(|m| m.id == model)),
        models: Arc::new(move |reader| menu.choices(reader).into_iter().map(|m| listed(&m)).collect()),
        learn: Arc::new(move |reader| {
            let (provider, reader) = (learning.clone(), reader.to_owned());
            Box::pin(async move { provider.learn_models(&reader).await })
        }),
        ..route(entry, ClaudeModel::Haiku.alias().to_owned(), "allowance")
    }
}

pub fn codex_models(provider: &CodexProvider, reader: &str) -> Vec<Model> {
    let choices = provider.choices(reader);
    if choices.is_empty() {
        return Vec::new();
    }
    std::iter::once(model(
        provider.route_model(),
        CODEX_DEFAULT_LABEL,
        Some(terms::chatgpt_chooses(Language::English)),
    ))
    .chain(choices.into_iter().map(|m| listed(&m)))
    .collect()
}

pub fn codex(entry: Entry, provider: &CodexProvider) -> AccountRoute {
    let (picks, menu, learning) = (provider.clone(), provider.clone(), provider.clone());
    AccountRoute {
        explains_plainly: true,
        chooses_model: true,
        accepts: Arc::new(move |reader, model| picks.choices(reader).iter().any(|m| m.id == model)),
        models: Arc::new(move |reader| codex_models(&menu, reader)),
        learn: Arc::new(move |_| {
            let provider = learning.clone();
            Box::pin(async move { provider.learn_models().await })
        }),
        ..route(entry, provider.route_model().to_owned(), "allowance")
    }
}

pub fn open_router(entry: Entry, model: String) -> AccountRoute {
    AccountRoute {
        free_terms: true,
        chooses_model: true,
        accepts: Arc::new(|_, model| OPENROUTER_MODEL.is_match(model)),
        ..route(entry, model, "unknown")
    }
}

pub fn plain(entry: Entry) -> AccountRoute {
    let model = entry.label.to_string();
    let charge = if entry.connections.declaration().payer == super::plugged::READER_PAYS {
        "allowance"
    } else {
        "none"
    };
    route(entry, model, charge)
}

pub fn plugged(entry: Entry, provider: &PluggedProvider) -> AccountRoute {
    let (picks, menu, learning) = (provider.clone(), provider.clone(), provider.clone());
    AccountRoute {
        chooses_model: provider.chooses_model(),
        accepts: Arc::new(move |reader, model| picks.choices(reader).iter().any(|m| m.id == model)),
        models: Arc::new(move |reader| menu.choices(reader).iter().map(listed).collect()),
        learn: Arc::new(move |reader| {
            let (provider, reader) = (learning.clone(), reader.to_owned());
            Box::pin(async move { provider.learn_models(&reader).await })
        }),
        ..plain(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openrouter_model_ids_are_checked_whole() {
        for good in ["synthetic/lantern-small:free", "a/b", "v.1/m_2.x:beta-3"] {
            assert!(OPENROUTER_MODEL.is_match(good), "{good}");
        }
        for bad in ["", "a", "/b", "a/", "a/b\n", "a b/c", "-a/b", "a/:b"] {
            assert!(!OPENROUTER_MODEL.is_match(bad), "{bad}");
        }
    }
}
