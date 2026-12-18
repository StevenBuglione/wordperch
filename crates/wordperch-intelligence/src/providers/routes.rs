//! The account routes a reader's task may run on (Kotlin `AccountRoute` and `AccountRoutes.routes`, `routesFor`,
//! `choice`, #191): each account the operator or owner turned on, with the model it is fixed to, what a request costs
//! before the provider reports it, whether the reader may pick its model per answer (#241), and the Explain-only
//! wrapping of an agent program that makes one grounded explanation rather than study sets (#170, #175).

use std::sync::{Arc, LazyLock};

use regex::Regex;
use wordperch_accounts::{Error, Result};

use super::accounts::Entry;
use super::claude::ClaudeModel;
use super::codex::CodexProvider;
use super::readers::ReaderProviders;
use super::task::{Draft, StudyItem, TaskRequest, TaskResult};
use super::{BoxFuture, Declaration};
use crate::catalog::{Model, ModelOption, account_of};
use crate::gate::{self, Receipt};
use crate::tasks::model::TaskProvider;
use crate::threads::ACCOUNT_PREFIX;

/// Whether a reader may pick a model on an account for one answer.
pub type AcceptsFn = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;
/// Every model an account offers a reader for the chat's menu, its own first.
pub type ModelsFn = Arc<dyn Fn(&str) -> Vec<Model> + Send + Sync>;

/// What a study task's provider failure is reported as (`ContractTasks.study`'s `unavailable`).
const UNAVAILABLE: &str = "local_provider_unavailable";
/// What the chat's model menu calls Codex's own choice (`CODEX_DEFAULT_LABEL`).
pub const CODEX_DEFAULT_LABEL: &str = "Codex's choice";
/// `CODEX_DEFAULT_ABOUT`.
pub const CODEX_DEFAULT_ABOUT: &str = "Codex picks the model for your plan.";

/// An OpenRouter model id: `vendor/model`, optionally with a variant such as `:free` (`OPENROUTER_MODEL`).
#[allow(clippy::expect_used, reason = "fixed pattern")]
static OPENROUTER_MODEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]{0,79}/[A-Za-z0-9][A-Za-z0-9_.:-]{0,119}$").expect("pattern")
});

/// One reader-account provider a task can run on (Kotlin `AccountRoute`).
#[derive(Clone)]
pub struct AccountRoute {
    pub entry: Entry,
    /// The model the route runs unless the reader picks another.
    pub model: String,
    /// `allowance`, `unknown` or `none`: what a request costs before the provider reports it.
    pub charge: &'static str,
    /// The provider makes one grounded explanation rather than study sets, as an agent program does.
    pub explains_only: bool,
    /// Readers' OpenRouter keys through OpenCode: Free models only, and its acceptance is the consent to send.
    pub free_terms: bool,
    /// The reader may pick this account's model for each chat answer.
    pub chooses_model: bool,
    accepts: AcceptsFn,
    models: ModelsFn,
}

impl std::fmt::Debug for AccountRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AccountRoute({}, {})", self.entry.id, self.model)
    }
}

impl AccountRoute {
    pub const fn id(&self) -> &'static str {
        self.entry.id
    }

    /// `account:<id>`, the choice a reader names it by.
    pub fn choice_id(&self) -> String {
        format!("{ACCOUNT_PREFIX}{}", self.entry.id)
    }

    pub fn connections(&self) -> &Arc<ReaderProviders> {
        &self.entry.connections
    }

    pub fn declaration(&self) -> &Declaration {
        self.entry.connections.declaration()
    }

    /// The tasks the provider declares, in declared order.
    pub fn tasks(&self) -> Vec<String> {
        self.declaration().task_names()
    }

    /// Whether `reader` may pick `model` on this account for one answer.
    pub fn accepts(&self, reader: &str, model: &str) -> bool {
        (self.accepts)(reader, model)
    }

    /// Every model this account offers `reader` for the chat's menu; empty when it lists only its own.
    pub fn models(&self, reader: &str) -> Vec<Model> {
        (self.models)(reader)
    }

    /// A `:free` model costs the reader nothing: a comparison on it is named, never confirmed.
    pub fn free(&self) -> bool {
        self.model.ends_with(":free")
    }

    /// Whether a comparison on this route costs the reader: their credits or their plan's quota.
    pub fn paid(&self) -> bool {
        self.declaration().payer != "local" && !self.free()
    }

    /// The picker's option for a reader whose account is `state` (`connected`, `needs_sign_in` or `offline`).
    pub fn option(&self, state: &str) -> ModelOption {
        let declaration = self.declaration();
        let mut tasks = self.tasks();
        tasks.sort();
        ModelOption {
            id: self.choice_id(),
            label: self.model.clone(),
            service: declaration.label.to_owned(),
            destination: declaration.recipient.to_owned(),
            tasks,
            status: if state == "connected" { "ready" } else { state }.to_owned(),
            billing: declaration.payer.to_owned(),
        }
    }

    /// Who answers, as Activity shows it, running `model` (`AiTaskProviders.of`).
    pub fn provider(&self, model: &str) -> TaskProvider {
        let declared = self.declaration();
        let free = model.ends_with(":free");
        TaskProvider {
            id: self.choice_id(),
            label: if free {
                format!("Free · {}", declared.label)
            } else {
                declared.label.to_owned()
            },
            monogram: declared.monogram.map_or_else(
                || wordperch_domain::kotlin::take(declared.label, 1).to_uppercase(),
                str::to_owned,
            ),
            account: Some(account_of(self.charge).to_owned()),
            model: Some(model.to_owned()),
            via: declared.via.map(str::to_owned),
            free,
        }
    }

    /// The route as the gate records and settles a call on it, running `model`.
    pub fn gate(&self, model: &str) -> gate::Route {
        gate::Route {
            id: self.id().to_owned(),
            charge: self.charge.to_owned(),
            paid: self.paid(),
            free_terms: self.free_terms,
            provider: self.provider(model),
            recipient: self.declaration().recipient.to_owned(),
        }
    }

    /// `run`: `request` for `reader` on this route. An Explain-only provider is asked for its one explanation of a
    /// plain Explain's passages, handed back as a one-item set that core grounds again; any other lens is a set it
    /// doesn't make.
    pub async fn run(&self, reader: &str, request: TaskRequest, receipt: &dyn Receipt) -> Result<TaskResult> {
        let connections = self.connections();
        let explaining = self.explains_only && request.task == "explain";
        let Some(study) = request.study.as_ref().filter(|_| explaining) else {
            return connections.run(reader, request, receipt).await;
        };
        // A provider's own failure here reads as `ContractTasks.study` reports it.
        let lens = study.lens.as_deref().unwrap_or("meaning");
        if study.mode != "explain" || lens != "meaning" || request.passages.is_empty() {
            return Err(Error::Failure(UNAVAILABLE));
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
        // Evidence that runs across two passages is still the reader's text, but no one passage holds it: no quote.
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

impl gate::Account for AccountRoute {
    fn run<'a>(
        &'a self,
        reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn Receipt,
    ) -> BoxFuture<'a, Result<TaskResult>> {
        Box::pin(Self::run(self, reader, request, receipt))
    }
}

fn route(entry: Entry, model: String, charge: &'static str) -> AccountRoute {
    AccountRoute {
        entry,
        model,
        charge,
        explains_only: false,
        free_terms: false,
        chooses_model: false,
        accepts: Arc::new(|_, _| false),
        models: Arc::new(|_| Vec::new()),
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

/// Claude's families as the chat's model menu lists them, Haiku first as the route's own (`claudeModels`).
pub fn claude_models() -> Vec<Model> {
    ClaudeModel::ALL
        .into_iter()
        .map(|m| Model {
            context: Some(200_000),
            reasoning: true,
            vision: true,
            ..model(m.alias(), m.label(), Some(m.about()))
        })
        .collect()
}

/// Each reader's own Claude plan (`AccountRoutes.claude`): Haiku unless they pick Sonnet or Opus, on the plan's own
/// limits.
pub fn claude(entry: Entry) -> AccountRoute {
    AccountRoute {
        explains_only: true,
        chooses_model: true,
        accepts: Arc::new(|_, model| ClaudeModel::of(model).is_some()),
        models: Arc::new(|_| claude_models()),
        ..route(entry, ClaudeModel::Haiku.alias().to_owned(), "allowance")
    }
}

/// What the chat's menu lists for a ChatGPT plan (`codexModels`): Codex's own choice, then every model Codex listed
/// for the plan; nothing until Codex has run once for this reader.
pub fn codex_models(provider: &CodexProvider, reader: &str) -> Vec<Model> {
    let listed = provider.choices(reader);
    if listed.is_empty() {
        return Vec::new();
    }
    std::iter::once(model(
        provider.route_model(),
        CODEX_DEFAULT_LABEL,
        Some(CODEX_DEFAULT_ABOUT),
    ))
    .chain(listed.into_iter().map(|m| Model {
        context: m.context,
        reasoning: m.reasoning,
        vision: m.vision,
        ..model(&m.slug, &m.label, m.description.as_deref())
    }))
    .collect()
}

/// The operator's own ChatGPT plan through Codex (`AccountRoutes.codex`): Codex picks the model unless the reader
/// picks one its plan lists.
pub fn codex(entry: Entry, provider: &CodexProvider) -> AccountRoute {
    let (picks, menu) = (provider.clone(), provider.clone());
    AccountRoute {
        explains_only: true,
        chooses_model: true,
        accepts: Arc::new(move |reader, model| picks.choices(reader).iter().any(|m| m.slug == model)),
        models: Arc::new(move |reader| codex_models(&menu, reader)),
        ..route(entry, provider.route_model().to_owned(), "allowance")
    }
}

/// Readers' OpenRouter keys through OpenCode (`readersOpenCode`), on `model`, the owner's free model: billed to the
/// reader's own key, so its charge is unknown until OpenRouter reports it.
pub fn open_router(entry: Entry, model: String) -> AccountRoute {
    AccountRoute {
        free_terms: true,
        chooses_model: true,
        accepts: Arc::new(|_, model| OPENROUTER_MODEL.is_match(model)),
        ..route(entry, model, "unknown")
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
