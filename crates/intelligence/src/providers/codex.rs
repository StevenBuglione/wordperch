use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::OwnedMutexGuard;
use wordperch_agents::host::NO_ENGINE;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runs::CredentialsOutcome;
use wordperch_harness_api::{Launch, Loaded, Model, Task, Values};
use zeroize::Zeroizing;

use super::hosting::Hosting;
use super::task::{Draft, TaskRequest, TaskResult};
use super::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Problem, SignIn,
};
use crate::gate::Usage;
use crate::harness::{self, Program, Quiet};

mod containers;
mod image;
mod sign_in;
mod stream;
mod vault;
mod voice;

pub use containers::{CodexContainers, environment, login_arguments, prompt, schema};
pub use image::{archive_layout, layout, plan, qualification, unpack};
pub use stream::{
    Answer, DevicePrompt, INSTRUCTIONS, account, compact, passage_answer, prompt as device_prompt, refusal, secrets,
    setting_off, valid_passage,
};
pub use vault::{AeadFn, Vault};
pub use voice::{CodexVoice, OFF, SIGNED_OUT, refusal as voice_refusal};
pub use wordperch_intelligence_api::providers::codex::Times;

pub const PROVIDER: &str = "codex";
pub const BINARY: &str = "/opt/codex/codex";
const SCHEMA: &str = "/opt/codex/explain.schema.json";
pub const LABEL: &str = "dev.wordperch.codex.sha256";
pub const AUTH: &str = "auth.json";
pub const MAX_AUTH: usize = 8192;
pub const MODELS: &str = "models_cache.json";
pub const MAX_MODELS: usize = 1 << 20;
pub const DEFAULT_MODEL: &str = "Codex";
pub const SETTING_OFF: &str = "Device code sign-in is off for this ChatGPT account. Turn on device code login in \
ChatGPT's security settings, or for a workspace account ask its admin to allow it in the workspace's permissions, \
then try again.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexProblem {
    Sandbox,
    SignedOut,
    Account,
    SignIn,
    Tool,
    Evidence,
    Failed,
    Cancelled,
    Timeout,
    SignInSetting,
}

impl CodexProblem {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sandbox => "SANDBOX",
            Self::SignedOut => "SIGNED_OUT",
            Self::Account => "ACCOUNT",
            Self::SignIn => "SIGN_IN",
            Self::Tool => "TOOL",
            Self::Evidence => "EVIDENCE",
            Self::Failed => "FAILED",
            Self::Cancelled => "CANCELLED",
            Self::Timeout => "TIMEOUT",
            Self::SignInSetting => "SIGN_IN_SETTING",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexFailure {
    pub problem: CodexProblem,
    pub detail: String,
}

impl CodexFailure {
    pub fn new(problem: CodexProblem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for CodexFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.problem.name(), self.detail)
    }
}

impl std::error::Error for CodexFailure {}

pub fn failure(problem: &CodexFailure) -> Failure {
    let category = match problem.problem {
        CodexProblem::Sandbox | CodexProblem::Timeout => Problem::Unavailable,
        CodexProblem::SignedOut => Problem::SignedOut,
        CodexProblem::Account => Problem::Account,
        CodexProblem::SignIn => Problem::SignInFailed,
        CodexProblem::SignInSetting => Problem::SignInSetting,
        CodexProblem::Cancelled => Problem::Cancelled,
        CodexProblem::Tool | CodexProblem::Evidence | CodexProblem::Failed => Problem::Failed,
    };
    Failure::with(category, problem.detail.clone())
}

fn sign_in_failure(problem: &CodexFailure) -> Failure {
    let category = match problem.problem {
        CodexProblem::Sandbox => Problem::Unavailable,
        CodexProblem::SignInSetting => Problem::SignInSetting,
        CodexProblem::SignedOut
        | CodexProblem::Account
        | CodexProblem::SignIn
        | CodexProblem::Tool
        | CodexProblem::Evidence
        | CodexProblem::Failed
        | CodexProblem::Cancelled
        | CodexProblem::Timeout => Problem::SignInFailed,
    };
    Failure::with(category, problem.detail.clone())
}

pub fn declaration() -> Declaration {
    Declaration {
        id: "codex".into(),
        label: "ChatGPT plan with Codex".into(),
        recipient: "openai".into(),
        payer: "chatgpt-plan".into(),
        tasks: vec![Capability {
            task: "explain",
            prose: false,
        }],
        cost: "Uses your own ChatGPT plan's Codex allowance. WordPerch and your household pay nothing.".into(),
        data_handling: "The passage goes to OpenAI through Codex under your ChatGPT account's data settings.".into(),
        monogram: Some("CG".into()),
        via: None,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Inner {
    hosting: Hosting,
    vault: Vault,
    model: Option<String>,
    times: Times,
    declaration: Declaration,
    steps: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    listed: Mutex<HashMap<String, Vec<Model>>>,
}

#[derive(Clone)]
pub struct CodexProvider(Arc<Inner>);

impl std::fmt::Debug for CodexProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodexProvider")
    }
}

impl CodexProvider {
    pub fn new(hosting: Hosting, vault: Vault, model: Option<String>, times: Times) -> Self {
        Self(Arc::new(Inner {
            hosting,
            vault,
            model,
            times,
            declaration: declaration(),
            steps: Mutex::default(),
            listed: Mutex::default(),
        }))
    }

    pub fn route_model(&self) -> &str {
        self.0.model.as_deref().unwrap_or(DEFAULT_MODEL)
    }

    pub fn choices(&self, reader: &str) -> Vec<Model> {
        lock(&self.0.listed).get(reader).cloned().unwrap_or_default()
    }

    pub fn models(&self, reader: &str) -> Vec<(String, String)> {
        let route = self.route_model();
        let own = (route.to_owned(), wordperch_core::utf16::take(route, 60).into_owned());
        std::iter::once(own)
            .chain(self.choices(reader).into_iter().map(|m| (m.id, m.label)))
            .collect()
    }

    async fn step(&self, reader: &str, arguments: &[String]) -> Result<Step, Failure> {
        let stored = self
            .0
            .vault
            .reveal(reader)
            .await
            .map_err(|reason| Failure::with(Problem::SignedOut, reason))?;
        let containers = self.0.pinned().await.map_err(|f| failure(&f))?;
        let guard = self.0.claim(reader)?;
        let mut step = Step::new(Arc::clone(&self.0), containers, reader, stored, guard);
        match step.launch(arguments).await {
            Ok(_) => Ok(step),
            Err(problem) => {
                step.refused(&problem).await;
                step.close(false).await;
                Err(failure(&problem))
            }
        }
    }
}

impl Inner {
    async fn harness(&self) -> Result<Arc<Loaded>, CodexFailure> {
        let found = self.hosting.harness(PROVIDER).await;
        found.map_err(|refused| CodexFailure::new(CodexProblem::Sandbox, refused.message()))
    }

    async fn pinned(&self) -> Result<CodexContainers, CodexFailure> {
        let found = async {
            let runtime = self.hosting.runtime.clone().ok_or(NO_ENGINE)?;
            let facts = self.hosting.verified(PROVIDER).await;
            let facts = facts.map_err(|e| e.message().to_owned())?;
            let prepare = self.hosting.prepare().await.map_err(|e| e.message().to_owned())?;
            Ok::<_, String>((runtime, facts, prepare))
        };
        let (runtime, facts, prepare) = found.await.map_err(|message| {
            self.hosting.runs.refused(PROVIDER, "other", &message);
            CodexFailure::new(CodexProblem::Sandbox, message)
        })?;
        let containers = CodexContainers::new(runtime, &facts.image, &prepare, Arc::clone(&self.hosting.proxy))?;
        Ok(containers.of_version(facts.version))
    }

    fn claim(&self, reader: &str) -> Result<OwnedMutexGuard<()>, Failure> {
        let step = Arc::clone(lock(&self.steps).entry(reader.to_owned()).or_default());
        step.try_lock_owned()
            .map_err(|_| Failure::with(Problem::Unavailable, "another Codex step is running for this reader"))
    }

    fn credentials(&self, outcome: CredentialsOutcome, reason: Option<&str>) {
        self.hosting.runs.credentials(PROVIDER, outcome, reason);
    }

    async fn remember(&self, containers: &CodexContainers, reader: &str) {
        let Ok(Some(bytes)) = containers.read_models(reader).await else {
            return;
        };
        if let Ok(harness) = self.harness().await {
            let listed = harness::models(&harness, String::from_utf8_lossy(&bytes).into_owned()).await;
            if !listed.is_empty() {
                lock(&self.listed).insert(reader.to_owned(), listed);
            }
        }
    }

    async fn write_back(&self, containers: &CodexContainers, reader: &str, stored: &Zeroizing<String>) {
        let read = match containers.read_auth(reader).await {
            Ok(Some(read)) => Zeroizing::new(read),
            Ok(None) => return,
            Err(_) => {
                return self.credentials(
                    CredentialsOutcome::Failed,
                    Some("The run's sign-in could not be read back"),
                );
            }
        };
        let Some(now) = compact(&read).map(Zeroizing::new) else {
            return self.credentials(CredentialsOutcome::Rejected, Some("Not a ChatGPT sign-in"));
        };
        if now.as_str() == stored.as_str() {
            return;
        }
        if account(now.as_bytes()) != account(stored.as_bytes()) {
            return self.credentials(CredentialsOutcome::Rejected, Some("Another ChatGPT account"));
        }
        match self.vault.replace_if(reader, stored.clone(), now).await {
            Ok(true) => self.credentials(CredentialsOutcome::Refreshed, None),
            Ok(false) => self.credentials(CredentialsOutcome::Discarded, None),
            Err(_) => self.credentials(
                CredentialsOutcome::Failed,
                Some("The refreshed sign-in could not be saved"),
            ),
        }
    }
}

pub struct Step {
    inner: Arc<Inner>,
    containers: CodexContainers,
    reader: String,
    stored: Zeroizing<String>,
    guard: Option<OwnedMutexGuard<()>>,
    process: Option<Arc<ContainerProcess>>,
}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodexStep(redacted)")
    }
}

impl Step {
    fn new(
        inner: Arc<Inner>,
        containers: CodexContainers,
        reader: &str,
        stored: Zeroizing<String>,
        guard: OwnedMutexGuard<()>,
    ) -> Self {
        Self {
            inner,
            containers,
            reader: reader.to_owned(),
            stored,
            guard: Some(guard),
            process: None,
        }
    }

    fn running(&self) -> Option<Program> {
        self.process.as_ref().map(|process| self.program(Arc::clone(process)))
    }

    fn program(&self, process: Arc<ContainerProcess>) -> Program {
        Program {
            process,
            secrets: secrets(&self.stored),
        }
    }

    async fn launch(&mut self, arguments: &[String]) -> Result<Program, CodexFailure> {
        let volume = self
            .containers
            .volume_with(&self.reader, self.stored.as_bytes())
            .await?;
        let process = Arc::new(self.containers.start(&volume, arguments).await?);
        self.process = Some(Arc::clone(&process));
        Ok(self.program(process))
    }

    pub async fn refused(&self, problem: &CodexFailure) {
        if problem.problem == CodexProblem::SignedOut {
            self.inner.vault.needs_relink(&self.reader).await;
        }
    }

    pub async fn close(mut self, kill: bool) {
        if let Some(process) = self.process.take()
            && (kill || process.wait_for(Duration::from_secs(10)).await.is_none())
        {
            process.destroy().await;
        }
        self.inner
            .write_back(&self.containers, &self.reader, &self.stored)
            .await;
        self.inner.remember(&self.containers, &self.reader).await;
        drop(self.containers.remove_volume(&self.reader).await);
        self.guard.take();
    }
}

fn arguments(launch: Option<&Launch>, values: Values<'_>) -> Result<Vec<String>, CodexFailure> {
    let filled = launch.and_then(|launch| launch.arguments(values));
    filled.ok_or_else(|| CodexFailure::new(CodexProblem::Sandbox, "Codex can't be started with this choice"))
}

fn units(counted: Option<u64>) -> Option<i64> {
    counted.and_then(|counted| i64::try_from(counted).ok())
}

fn told(failure: &wordperch_harness_api::Failure) -> CodexFailure {
    use wordperch_harness_api::Problem;
    let problem = match failure.problem {
        Problem::SignedOut => CodexProblem::SignedOut,
        Problem::Account | Problem::Credit | Problem::Quota => CodexProblem::Account,
        Problem::Cancelled => CodexProblem::Cancelled,
        Problem::OutcomeUnknown => CodexProblem::Timeout,
        Problem::NotAllowed => CodexProblem::Tool,
        Problem::Unavailable | Problem::Failed | Problem::Unsupported => CodexProblem::Failed,
    };
    let detail = failure.detail.as_deref().unwrap_or("did not answer");
    CodexFailure::new(problem, format!("Codex {detail}"))
}

async fn explain(
    step: &mut Step,
    harness: &Loaded,
    arguments: &[String],
    passage: &str,
    limit: Duration,
) -> Result<(Answer, harness::Answer), CodexFailure> {
    let late = || {
        let seconds = limit.as_secs();
        CodexFailure::new(
            CodexProblem::Timeout,
            format!("Codex did not answer within {seconds} seconds"),
        )
    };
    let body = async {
        let program = step.launch(arguments).await?;
        let task = Task {
            name: "explain".into(),
            instructions: INSTRUCTIONS.into(),
            prompt: prompt(passage),
            schema: Some(schema()),
            program_version: step.containers.version.clone(),
            ..Task::default()
        };
        let answered = harness::answer(harness, program, task, limit, &Quiet).await;
        answered.map_err(|failure| told(&failure))
    };
    let answered = tokio::time::timeout(limit, body)
        .await
        .unwrap_or_else(|_| Err(late()))?;
    let grounded = passage_answer(&answered.text, passage)
        .ok_or_else(|| CodexFailure::new(CodexProblem::Evidence, "the answer was not grounded in the passage"))?;
    Ok((grounded, answered))
}

impl Inner {
    async fn run(self: Arc<Self>, request: TaskRequest, route: String) -> Result<TaskResult, Failure> {
        let reader = request.reader.clone();
        let picked = request.model.clone().filter(|m| *m != route);
        let listed = lock(&self.listed).get(&reader).cloned().unwrap_or_default();
        if picked.as_ref().is_some_and(|p| !listed.iter().any(|m| m.id == *p)) {
            return Err(Failure::new(Problem::Unsupported));
        }
        let model = picked.or_else(|| self.model.clone());
        if request.task != "explain" || request.study.is_some() {
            return Err(Failure::new(Problem::Unsupported));
        }
        let [passage] = request.passages.as_slice() else {
            return Err(Failure::new(Problem::Unsupported));
        };
        let harness = self.harness().await.map_err(|f| failure(&f))?;
        let values = Values {
            model: model.as_deref(),
            ..Values::default()
        };
        let arguments = arguments(harness.spec.task.as_ref(), values).map_err(|f| failure(&f))?;
        let stored = self
            .vault
            .reveal(&reader)
            .await
            .map_err(|reason| Failure::with(Problem::SignedOut, reason))?;
        let containers = self.pinned().await.map_err(|f| failure(&f))?;
        let guard = self.claim(&reader)?;
        let step = Step::new(Arc::clone(&self), containers, &reader, stored, guard);
        let (_stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let passage = passage.clone();
        let limit = self.times.run;
        let ran = tokio::spawn(async move { stepped(step, harness, arguments, passage, limit, stopped).await }).await;
        let answer = ran.unwrap_or_else(|_| Err(CodexFailure::new(CodexProblem::Failed, "the step ended")));
        let (answer, told) = answer.map_err(|f| failure(&f))?;
        Ok(TaskResult {
            draft: Draft::Explanation {
                meaning: answer.meaning,
                evidence: answer.evidence,
            },
            usage: Usage {
                model,
                input_units: units(told.usage.input_units),
                output_units: units(told.usage.output_units),
                reference: told.reference,
                ..Usage::default()
            },
        })
    }
}

async fn stepped(
    mut step: Step,
    harness: Arc<Loaded>,
    arguments: Vec<String>,
    passage: String,
    limit: Duration,
    stopped: tokio::sync::oneshot::Receiver<()>,
) -> Result<(Answer, harness::Answer), CodexFailure> {
    let answer = tokio::select! {
        answer = explain(&mut step, &harness, &arguments, &passage, limit) => answer,
        _ = stopped => Err(CodexFailure::new(CodexProblem::Cancelled, "stopped")),
    };
    let ended = matches!(
        &answer,
        Err(CodexFailure {
            problem: CodexProblem::Cancelled | CodexProblem::Timeout,
            ..
        })
    );
    if let Err(problem) = &answer {
        step.refused(problem).await;
    }
    step.close(ended).await;
    answer
}

impl AccountProvider for CodexProvider {
    fn declaration(&self) -> &Declaration {
        &self.0.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            Ok(if self.0.vault.state(reader).await.as_deref() == Some("linked") {
                AccountStatus::Connected
            } else {
                AccountStatus::SignedOut
            })
        })
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(Arc::clone(&self.0).begin(reader))
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(self.0.disconnect(reader))
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(Arc::clone(&self.0).run(request, self.route_model().to_owned()))
    }
}
