use std::sync::Arc;
use std::time::Duration;

use super::codex::valid_passage;
use super::desk::Connected;
use super::formats::{RouterFormat, written_tasks};
use super::hosting::Hosting;
use super::task::{Draft, TaskRequest, TaskResult};
use super::{AccountProvider, AccountStatus, BoxFuture, Declaration, Disconnection, Failure, Problem, SignIn};
use crate::harness::Listening;
use wordperch_core::told::Told;
use wordperch_harness_api::{AccountState, Allowance, Model, OperationKind};
use wordperch_providers_api::gate::{Plan, Usage};

mod catalog;
mod checks;
mod containers;
mod image;
mod session;
mod stream;

pub use containers::{
    ClaudeContainers, ClaudeRun, NONCE, Program, Step, environment, schema, sign_in_arguments, sign_out_arguments,
};
pub use image::{
    BinaryRefusal, ClaudeInstall, LauncherFn, anthropic_builds, bundled_launcher, interpreter, layout, plan, plan_with,
    qualification, verify,
};
pub use session::{Asked, ClaudeSignIn, Transcript, account as status, answer, explain, sign_out};
pub use stream::{
    CREDENTIALS_LIMIT, CredentialsReport, clean_code, describe_code, expected, redact, valid_authorize_url, valid_code,
};

pub const PROVIDER: &str = "claude";
pub const BINARY: &str = "/opt/claude/claude";
pub const LABEL: &str = "dev.wordperch.claude.sha256";
pub const LAUNCH: &str = "/opt/claude/launch";
pub const LAUNCH_LABEL: &str = "dev.wordperch.claude.launch.sha256";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeProblem {
    Binary,
    Sandbox,
    Profile,
    SignedOut,
    Account,
    SignIn,
    Isolation,
    Response,
    Evidence,
    Cancelled,
    Timeout,
}

impl ClaudeProblem {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Binary => "BINARY",
            Self::Sandbox => "SANDBOX",
            Self::Profile => "PROFILE",
            Self::SignedOut => "SIGNED_OUT",
            Self::Account => "ACCOUNT",
            Self::SignIn => "SIGN_IN",
            Self::Isolation => "ISOLATION",
            Self::Response => "RESPONSE",
            Self::Evidence => "EVIDENCE",
            Self::Cancelled => "CANCELLED",
            Self::Timeout => "TIMEOUT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeFailure {
    pub problem: ClaudeProblem,
    pub detail: Option<String>,
}

impl ClaudeFailure {
    pub const fn new(problem: ClaudeProblem) -> Self {
        Self { problem, detail: None }
    }

    pub fn with(problem: ClaudeProblem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: Some(detail.into()),
        }
    }

    pub const fn message(&self) -> &'static str {
        self.problem.name()
    }
}

impl std::fmt::Display for ClaudeFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.problem.name())
    }
}

impl std::error::Error for ClaudeFailure {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeModel {
    Haiku,
    Sonnet,
    Opus,
}

impl ClaudeModel {
    pub const ALL: [Self; 3] = [Self::Haiku, Self::Sonnet, Self::Opus];

    pub const fn alias(self) -> &'static str {
        match self {
            Self::Haiku => "haiku",
            Self::Sonnet => "sonnet",
            Self::Opus => "opus",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Haiku => "Haiku",
            Self::Sonnet => "Sonnet",
            Self::Opus => "Opus",
        }
    }

    pub fn of(alias: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.alias() == alias)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub status: Duration,
    pub early: Duration,
    pub sign_out: Duration,
    pub address: Duration,
    pub submit: Duration,
    pub answer: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            status: Duration::from_secs(20),
            early: Duration::from_secs(3),
            sign_out: Duration::from_secs(30),
            address: Duration::from_secs(20),
            submit: Duration::from_secs(60),
            answer: Duration::from_secs(180),
        }
    }
}

pub fn declaration() -> Declaration {
    Declaration {
        id: PROVIDER.into(),
        label: "Claude".into(),
        recipient: "anthropic".into(),
        payer: "claude-plan".into(),
        tasks: written_tasks(),
        cost: Told::said(|language| {
            language.pick(
                "Counts against the reader's own Claude plan limits. WordPerch charges nothing.",
                "Cuenta para los límites de tu propio plan de Claude. WordPerch no cobra nada.",
            )
        }),
        data_handling: Told::said(|language| {
            language.pick(
                "Your question and the passages it needs go to Anthropic, under your own Claude plan terms and settings.",
                "Tu pregunta y los pasajes que necesita van a Anthropic, según las condiciones y los ajustes de tu propio \
                 plan de Claude.",
            )
        }),
        monogram: Some("CL".into()),
        via: None,
    }
}

fn failure(problem: &ClaudeFailure, otherwise: Problem) -> Failure {
    let category = match problem.problem {
        ClaudeProblem::Sandbox => Problem::Unavailable,
        ClaudeProblem::SignedOut => Problem::SignedOut,
        ClaudeProblem::Account => Problem::Account,
        ClaudeProblem::Cancelled => Problem::Cancelled,
        ClaudeProblem::Binary
        | ClaudeProblem::Profile
        | ClaudeProblem::SignIn
        | ClaudeProblem::Isolation
        | ClaudeProblem::Response
        | ClaudeProblem::Evidence
        | ClaudeProblem::Timeout => otherwise,
    };
    Failure {
        problem: category,
        detail: problem.detail.clone(),
    }
}

const REQUIREMENT: &str = "Failed requirement.";

#[derive(Clone)]
pub struct ClaudeProvider(Arc<Inner>);

struct Inner {
    hosting: Hosting,
    times: Times,
    declaration: Declaration,
    listed: catalog::Listed,
    checks: Arc<checks::Checks>,
}

impl std::fmt::Debug for ClaudeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaudeProvider")
    }
}

impl ClaudeProvider {
    pub fn new(hosting: Hosting, times: Times) -> Self {
        Self(Arc::new(Inner {
            hosting,
            times,
            declaration: declaration(),
            listed: catalog::Listed::default(),
            checks: Arc::default(),
        }))
    }

    pub fn choices(&self, reader: &str) -> Vec<Model> {
        self.0.choices(reader)
    }

    pub async fn learn_models(&self, reader: &str) {
        self.0.learn(reader).await;
    }
}

impl Inner {
    fn refusing(&self, kind: &str, failure: ClaudeFailure) -> ClaudeFailure {
        let reason = failure.detail.as_deref().unwrap_or("Claude could not start");
        self.hosting.runs.refused(PROVIDER, kind, reason);
        failure
    }

    fn sandbox(&self, kind: &str, failure: &wordperch_agents::Error) -> ClaudeFailure {
        self.refusing(kind, ClaudeFailure::with(ClaudeProblem::Sandbox, failure.message()))
    }

    async fn has(&self, reader: &str) -> Result<bool, ClaudeFailure> {
        let runtime = self.hosting.runtime().map_err(|e| self.sandbox("status", &e))?;
        runtime
            .has_volume(PROVIDER, reader)
            .await
            .map_err(|e| self.sandbox("status", &e))
    }

    async fn program(&self, reader: &str) -> Result<Program, ClaudeFailure> {
        let runtime = self.hosting.runtime().map_err(|e| self.sandbox("other", &e))?.clone();
        let facts = self
            .hosting
            .verified(PROVIDER)
            .await
            .map_err(|e| self.sandbox("other", &e))?;
        let prepare = self.hosting.prepare().await.map_err(|e| self.sandbox("other", &e))?;
        let runs = Some(Arc::clone(&self.hosting.runs));
        let containers = ClaudeContainers::new(runtime, &facts.image, &prepare, Arc::clone(&self.hosting.proxy), runs)
            .map_err(|f| self.refusing("other", f))?
            .knowing(self.checks.of(reader));
        let harness = self.hosting.harness(PROVIDER).await;
        let harness = harness.map_err(|e| self.sandbox("other", &e))?;
        let volume = containers.volume(reader).await.map_err(|f| self.refusing("other", f))?;
        Ok(Program {
            containers,
            version: facts.version,
            sha256: facts.sha256,
            volume,
            harness,
            runs: Some(Arc::clone(&self.hosting.runs)),
        })
    }

    async fn session(&self, reader: &str, create: bool) -> Result<Option<Program>, Failure> {
        if !super::valid_reader(reader) {
            return Err(Failure::with(Problem::Failed, REQUIREMENT));
        }
        let unavailable = |f: ClaudeFailure| failure(&f, Problem::Unavailable);
        if !create && !self.has(reader).await.map_err(unavailable)? {
            self.checks.of(reader).forget();
            return Ok(None);
        }
        self.program(reader).await.map(Some).map_err(unavailable)
    }

    fn stand_by(self: &Arc<Self>, reader: &str) {
        let Some(looking) = self.checks.of(reader).look_early() else {
            return;
        };
        let (inner, reader) = (Arc::clone(self), reader.to_owned());
        tokio::spawn(async move {
            if let Ok(Some(program)) = inner.session(&reader, false).await {
                tokio::join!(
                    inner.hosting.desk.stand_by(PROVIDER),
                    session::look_early(&program, &inner.times, &looking)
                );
            }
            drop(looking);
        });
    }

    async fn remove(&self, reader: &str) -> Result<(), ClaudeFailure> {
        let runtime = self.hosting.runtime().map_err(|e| self.sandbox("sign_out", &e))?;
        runtime
            .remove_volume(PROVIDER, reader)
            .await
            .map_err(|e| self.sandbox("sign_out", &e))
    }

    async fn run(&self, mut request: TaskRequest) -> Result<TaskResult, Failure> {
        let model = request.model.as_deref().unwrap_or(ClaudeModel::Haiku.alias());
        if ClaudeModel::of(model).is_none() && !self.choices(&request.reader).iter().any(|m| m.id == model) {
            return Err(Failure::new(Problem::Unsupported));
        }
        let program = self
            .session(&request.reader, false)
            .await?
            .ok_or(Failure::new(Problem::SignedOut))?;
        let model = model.to_owned();
        let model = model.as_str();
        let desk = self.hosting.desk.connect(PROVIDER, &mut request).await;
        let desk = Arc::new(desk.map_err(|e| failure(&self.sandbox("answer", &e), Problem::Unavailable))?);
        let format = RouterFormat::of(&request).ok_or(Failure::new(Problem::Unsupported))?;
        let plain = request.task == "explain" && request.study.is_none();
        let passage = match request.passages.as_slice() {
            [passage] if plain && valid_passage(passage) => passage,
            _ => return self.write(&program, model, (&request, &format), desk).await,
        };
        let (answer, allowance) = explain(&program, &self.times, model, passage, desk)
            .await
            .map_err(|f| failure(&f, Problem::Failed))?;
        Ok(TaskResult {
            draft: Draft::Explanation {
                meaning: answer.meaning,
                evidence: answer.evidence,
            },
            usage: Usage {
                plan: allowance.map(share),
                ..Usage::default()
            },
        })
    }
}

const fn share(allowance: Allowance) -> Plan {
    Plan {
        used: allowance.used,
        resets_at: allowance.resets_at,
    }
}

fn worded(text: &str) -> Option<String> {
    let reply: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(reply.get("answer")?.as_str()?.to_owned())
}

fn prose_schema() -> String {
    serde_json::json!({
        "type": "object",
        "properties": {"answer": {"type": "string"}},
        "required": ["answer"],
        "additionalProperties": false,
    })
    .to_string()
}

impl Inner {
    async fn write(
        &self,
        program: &Program,
        model: &str,
        (request, format): (&TaskRequest, &RouterFormat),
        desk: Arc<Connected>,
    ) -> Result<TaskResult, Failure> {
        let asked = Asked {
            name: request.task.clone(),
            instructions: format.instructions(request),
            prompt: format.prompt(request),
            schema: format.schema.as_ref().map_or_else(prose_schema, ToString::to_string),
            desk,
            limit: request.patience(self.times.answer),
        };
        let form = program.harness.thinking(OperationKind::Task);
        let listening = Listening::thoughts(request, form);
        let answered = answer(program, &self.times, model, asked, &listening)
            .await
            .map_err(|f| failure(&f, Problem::Failed))?;
        let text = if format.prose() {
            worded(&answered.text)
        } else {
            Some(answered.text)
        };
        let draft = text.and_then(|text| format.answered(&text, ""));
        let units = |count: Option<u64>| count.and_then(|count| i64::try_from(count).ok());
        Ok(TaskResult {
            draft: draft.ok_or_else(|| Failure::with(Problem::Failed, "the answer has another shape"))?,
            usage: Usage {
                input_units: units(answered.usage.input_units),
                output_units: units(answered.usage.output_units),
                model: answered.usage.model,
                plan: answered.allowance.map(share),
                ..Usage::default()
            },
        })
    }
}

fn status_of(account: AccountState) -> AccountStatus {
    match account {
        AccountState::SignedOut => AccountStatus::SignedOut,
        AccountState::Connected => AccountStatus::Connected,
        AccountState::OtherAccount => AccountStatus::OtherAccount,
    }
}

struct Flow(ClaudeSignIn);

impl SignIn for Flow {
    fn authorize_url(&self) -> &str {
        &self.0.authorize_url
    }

    fn domain(&self) -> &'static str {
        "claude.ai"
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        let code = clean_code(pasted);
        if !valid_code(&code) {
            return Err(Failure::with(Problem::SignInCodeFormat, describe_code(&code)));
        }
        Ok(code)
    }

    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            let code = zeroize::Zeroizing::new(code);
            self.0.submit(&code).await.map(status_of).map_err(|f| Failure {
                problem: Problem::SignInFailed,
                detail: f.detail,
            })
        })
    }

    fn cancel(&self) {
        self.0.cancel();
    }
}

impl AccountProvider for ClaudeProvider {
    fn declaration(&self) -> &Declaration {
        &self.0.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            let Some(program) = self.0.session(reader, false).await? else {
                return Ok(AccountStatus::SignedOut);
            };
            session::account(&program, &self.0.times)
                .await
                .map(status_of)
                .map_err(|f| failure(&f, Problem::Failed))
        })
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        self.0.listed.forget(reader);
        Box::pin(async move {
            let program = self
                .0
                .session(reader, true)
                .await?
                .ok_or(Failure::new(Problem::Unavailable))?;
            let flow = ClaudeSignIn::start(&program, &self.0.times)
                .await
                .map_err(|f| Failure {
                    problem: if f.problem == ClaudeProblem::Sandbox {
                        Problem::Unavailable
                    } else {
                        Problem::SignInFailed
                    },
                    detail: f.detail,
                })?;
            let flow: Box<dyn SignIn> = Box::new(Flow(flow));
            Ok(flow)
        })
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async move {
            let Some(program) = self.0.session(reader, false).await? else {
                return Ok(Disconnection::Absent);
            };
            let after = sign_out(&program, &self.0.times).await.ok();
            if after != Some(AccountState::SignedOut) {
                self.0.checks.of(reader).forget();
                return Ok(Disconnection::Unconfirmed);
            }
            self.0
                .remove(reader)
                .await
                .map_err(|f| failure(&f, Problem::Unavailable))?;
            self.0.listed.forget(reader);
            Ok(Disconnection::Removed)
        })
    }

    fn stand_by(&self, reader: &str) {
        self.0.stand_by(reader);
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(self.0.run(request))
    }
}
