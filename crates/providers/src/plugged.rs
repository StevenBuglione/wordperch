use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_core::language::Language;
use wordperch_core::told::Told as Texts;
use wordperch_harness_api::{AccountState, Launch, Model, Problem as Told, ProgramSignIn, Supplied, Task, Values};
use wordperch_signals::pace::Stage;

use super::formats::{RouterFormat, written_tasks};
use super::hosting::Hosting;
use super::task::{TaskRequest, TaskResult};
use super::{AccountProvider, AccountStatus, BoxFuture, Declaration, Disconnection, Failure, Problem, SignIn};
use crate::harness::{self, Listening};
use wordperch_providers_api::gate::{Plan, Usage};

mod image;
mod models;
mod rooms;
mod sandbox;
mod sign_in;
mod supply;
pub mod voice;

pub use image::plan;
pub use supply::{recipe, supplied};

use rooms::Rooms;
use sandbox::Sandbox;

pub use wordperch_providers_api::{OWNER_PAYS, READER_PAYS};

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub status: Duration,
    pub address: Duration,
    pub submit: Duration,
    pub device: Duration,
    pub answer: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            status: Duration::from_secs(20),
            address: Duration::from_secs(20),
            submit: Duration::from_secs(60),
            device: Duration::from_secs(600),
            answer: Duration::from_secs(180),
        }
    }
}

fn sentence(text: &str) -> &str {
    text.trim().trim_end_matches('.')
}

fn cost(vendor: &str, name: &str, reader_pays: bool, language: Language) -> String {
    if reader_pays {
        match language {
            Language::English => format!("Uses your own {vendor} account and its limits. WordPerch charges nothing."),
            Language::Spanish => format!("Usa tu propia cuenta de {vendor} y sus límites. WordPerch no cobra nada."),
        }
    } else {
        match language {
            Language::English => format!("Your server's owner provides {name}. It costs you nothing."),
            Language::Spanish => {
                format!("{name} corre a cargo del administrador de tu servidor. A ti no te cuesta nada.")
            }
        }
    }
}

fn handling(supplied: &Supplied, language: Language) -> String {
    let (sends, to, kept) = (
        sentence(&supplied.sends),
        sentence(&supplied.recipient),
        sentence(&supplied.kept),
    );
    let facts = match language {
        Language::English => format!("Sends: {sends}. To: {to}. Kept: {kept}."),
        Language::Spanish => format!("Envía: {sends}. A: {to}. Se guarda: {kept}."),
    };
    if supplied.reviewed {
        return facts;
    }
    let warning = language.pick(
        "WordPerch hasn't reviewed this program.",
        "WordPerch no ha revisado este programa.",
    );
    format!("{facts} {warning}")
}

pub fn declaration(supplied: &Supplied) -> Declaration {
    let supply = &supplied.supply;
    let offered = written_tasks()
        .into_iter()
        .filter(|offered| supply.tasks.iter().any(|task| task == offered.task));
    Declaration {
        id: supplied.id.clone().into(),
        label: supply.name.clone().into(),
        recipient: supplied.recipient.clone().into(),
        payer: if supplied.reader_pays { READER_PAYS } else { OWNER_PAYS }.into(),
        tasks: offered.collect(),
        cost: Texts::said(|language| cost(&supply.vendor, &supply.name, supplied.reader_pays, language)),
        data_handling: Texts::said(|language| handling(supplied, language)),
        monogram: None,
        via: None,
    }
}

#[derive(Clone)]
pub struct PluggedProvider(Arc<Inner>);

struct Inner {
    hosting: Hosting,
    supplied: Arc<Supplied>,
    declaration: Declaration,
    times: Times,
    listed: models::Listed,
    rooms: Rooms,
}

impl std::fmt::Debug for PluggedProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PluggedProvider({})", self.0.supplied.id)
    }
}

fn status_of(state: AccountState) -> AccountStatus {
    match state {
        AccountState::SignedOut => AccountStatus::SignedOut,
        AccountState::Connected => AccountStatus::Connected,
        AccountState::OtherAccount => AccountStatus::OtherAccount,
    }
}

fn took(stage: Stage, begun: Instant) {
    if let Some(trace) = wordperch_signals::current() {
        trace.took(stage, begun.elapsed());
    }
}

fn unavailable(why: impl Into<String>) -> Failure {
    Failure::with(Problem::Unavailable, why)
}

fn told(name: &str, failure: &wordperch_harness_api::Failure) -> Failure {
    let problem = match failure.problem {
        Told::SignedOut => Problem::SignedOut,
        Told::Account => Problem::Account,
        Told::Cancelled => Problem::Cancelled,
        Told::Unavailable => Problem::Unavailable,
        Told::Failed => Problem::Failed,
        Told::NotAllowed => Problem::NotAllowed,
        Told::Unsupported => Problem::Unsupported,
        Told::Credit => Problem::Credit,
        Told::Quota => Problem::Quota,
        Told::OutcomeUnknown => Problem::OutcomeUnknown,
    };
    Failure::with(
        problem,
        format!("{name} {}", failure.detail.as_deref().unwrap_or("did not answer")),
    )
}

fn shared(failure: Failure) -> wordperch_harness_api::Failure {
    let problem = if failure.problem == Problem::SignedOut {
        Told::SignedOut
    } else if failure.problem == Problem::Account {
        Told::Account
    } else {
        Told::Unavailable
    };
    wordperch_harness_api::Failure::new(problem, failure.detail.unwrap_or_default())
}

pub(super) fn unfenced(text: &str) -> &str {
    let text = text.trim();
    let inner = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|rest| rest.strip_suffix("```"));
    inner.map_or(text, str::trim)
}

impl PluggedProvider {
    pub fn new(hosting: Hosting, supplied: Arc<Supplied>, times: Times) -> Self {
        Self(Arc::new(Inner {
            declaration: declaration(&supplied),
            hosting,
            supplied,
            times,
            listed: models::Listed::default(),
            rooms: Rooms::default(),
        }))
    }

    pub fn chooses_model(&self) -> bool {
        self.0.supplied.lists_models
    }

    pub fn choices(&self, reader: &str) -> Vec<Model> {
        self.0.listed.choices(reader)
    }

    pub async fn learn_models(&self, reader: &str) {
        self.0.learn(reader).await;
    }
}

impl Inner {
    async fn open(&self, reader: &str, create: bool) -> Result<Option<Sandbox>, Failure> {
        if !super::valid_reader(reader) {
            return Err(Failure::with(Problem::Failed, "Failed requirement."));
        }
        let opened = Sandbox::open(&self.hosting, &self.supplied, reader, create).await;
        opened.map_err(|failure| {
            self.hosting.runs.refused(&self.supplied.id, "other", failure.message());
            unavailable(failure.message())
        })
    }

    async fn account(&self, sandbox: &Sandbox) -> Result<AccountState, Failure> {
        let supply = &self.supplied.supply;
        if supply.sign_in == ProgramSignIn::None {
            return Ok(AccountState::Connected);
        }
        let launch = sandbox.loaded.spec.account.as_ref();
        let arguments = launch.and_then(|launch| launch.arguments(Values::default()));
        let arguments = arguments.ok_or_else(|| unavailable("has no account command"))?;
        let run = sandbox.start("status", &arguments).await?;
        let state = harness::account(&sandbox.loaded, run.driven(), self.times.status).await;
        run.close().await;
        state.map_err(|failure| told(&supply.name, &failure))
    }

    async fn status(&self, reader: &str) -> Result<AccountStatus, Failure> {
        match self.open(reader, false).await? {
            Some(sandbox) => self.account(&sandbox).await.map(status_of),
            None => Ok(AccountStatus::SignedOut),
        }
    }

    async fn sign_out(&self, sandbox: &Sandbox) -> Result<bool, Failure> {
        let supply = &self.supplied.supply;
        if supply.sign_in == ProgramSignIn::None {
            return Ok(true);
        }
        let Some(arguments) = &supply.sign_out else {
            return Ok(false);
        };
        let run = sandbox.start("sign_out", arguments).await?;
        let left = run.ended(self.times.submit).await;
        run.close().await;
        Ok(left.is_some() && self.account(sandbox).await? == AccountState::SignedOut)
    }

    async fn disconnect(&self, reader: &str) -> Result<Disconnection, Failure> {
        let Some(_quiet) = self.rooms.after_voice(reader, self.times.address).await else {
            return Ok(Disconnection::Unconfirmed);
        };
        let Some(sandbox) = self.open(reader, false).await? else {
            return Ok(Disconnection::Absent);
        };
        if !self.sign_out(&sandbox).await.unwrap_or(false) {
            return Ok(Disconnection::Unconfirmed);
        }
        self.listed.forget(reader);
        let removed = sandbox.remove_volume().await;
        removed.map_err(|failure| unavailable(failure.message()))?;
        Ok(Disconnection::Removed)
    }

    async fn run(&self, mut request: TaskRequest) -> Result<TaskResult, Failure> {
        let supply = &self.supplied.supply;
        let unsupported = || Failure::new(Problem::Unsupported);
        let offered = |model: &String| self.listed.choices(&request.reader).iter().any(|one| one.id == *model);
        if !request.model.as_ref().is_none_or(offered) || !supply.tasks.contains(&request.task) {
            return Err(unsupported());
        }
        let quiet = self.rooms.shared(&request.reader);
        let _quiet = quiet.ok_or_else(|| unavailable(format!("{} is in a live conversation", supply.name)))?;
        let begun = Instant::now();
        let sandbox = self.open(&request.reader, false).await?;
        let mut sandbox = sandbox.ok_or(Failure::new(Problem::SignedOut))?;
        let most = self.supplied.tool_result_bytes;
        let desk = self
            .hosting
            .desk
            .connect_within(&self.supplied.id, &mut request, most)
            .await;
        let desk = desk.map_err(|e| unavailable(e.message()))?;
        sandbox.reach(&desk.address);
        let format = RouterFormat::of(&request).ok_or_else(unsupported)?;
        let instructions = format.instructions(&request);
        let schema = format.schema.as_ref().map(ToString::to_string);
        let launch = sandbox.loaded.spec.task.as_ref();
        let started_with = launch.is_some_and(Launch::names_model);
        let values = Values {
            model: request.model.as_deref().filter(|_| started_with),
            instructions: Some(&instructions),
            schema: schema.as_deref(),
            voice: None,
            tools: Some(desk.server()),
        };
        let arguments = launch.and_then(|launch| launch.arguments(values));
        let arguments = arguments.ok_or_else(|| unavailable("can't be started for this task"))?;
        let task = Task {
            name: request.task.clone(),
            instructions,
            prompt: format.prompt(&request),
            schema,
            model: request.model.clone(),
            program_version: supply.version.clone(),
            tools: desk.tools.clone(),
            ..Task::default()
        };
        let limit = request.patience(self.times.answer);
        let listener = Listening::to(&request, &sandbox.loaded);
        took(Stage::Checks, begun);
        let begun = Instant::now();
        sandbox.configure().await?;
        let run = sandbox.start(format.name, &arguments).await?;
        took(Stage::Container, begun);
        let answered = harness::answer(&sandbox.loaded, run.driven(), task, limit, &listener).await;
        run.close().await;
        let answer = answered.map_err(|failure| told(&supply.name, &failure))?;
        if let Some(reference) = &answer.reference {
            (request.on_reference)(reference);
        }
        let text = if format.prose() {
            answer.text.as_str()
        } else {
            unfenced(&answer.text)
        };
        let draft = format
            .answered(text, "")
            .ok_or_else(|| Failure::with(Problem::Failed, "the answer has another shape"))?;
        let units = |count: Option<u64>| count.and_then(|count| i64::try_from(count).ok());
        Ok(TaskResult {
            draft,
            usage: Usage {
                input_units: units(answer.usage.input_units),
                output_units: units(answer.usage.output_units),
                model: answer.usage.model,
                plan: answer.allowance.map(|plan| Plan {
                    used: plan.used,
                    resets_at: plan.resets_at,
                }),
                ..Usage::default()
            },
        })
    }
}

impl AccountProvider for PluggedProvider {
    fn declaration(&self) -> &Declaration {
        &self.0.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(self.0.status(reader))
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async move {
            let sandbox = self.0.open(reader, true).await?;
            let sandbox = sandbox.ok_or(Failure::new(Problem::Unavailable))?;
            sign_in::begin(self.clone(), sandbox).await
        })
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(self.0.disconnect(reader))
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(self.0.run(request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fenced_answer_is_read_like_a_plain_one() {
        for text in ["{\"a\":1}", "```json\n{\"a\":1}\n```", " ```\n{\"a\":1}``` "] {
            assert_eq!(unfenced(text), "{\"a\":1}");
        }
    }

    #[test]
    fn what_a_program_costs_is_said_in_both_languages() {
        let own = |language| cost("Sample", "Barge", true, language);
        let shared = |language| cost("Sample", "Barge", false, language);
        assert!(own(Language::English).starts_with("Uses your own Sample account"));
        assert!(own(Language::Spanish).starts_with("Usa tu propia cuenta de Sample"));
        assert!(shared(Language::English).starts_with("Your server's owner provides Barge"));
        assert!(shared(Language::Spanish).starts_with("Barge corre a cargo de"));
    }
}
