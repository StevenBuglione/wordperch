//! Each reader's own ChatGPT plan through `OpenAI`'s unmodified Codex CLI, run only in the agent runtime's sandbox
//! (Kotlin `CodexProvider` and `shared/intelligence/codex/Codex.kt`, #170, #154). Off until its inference path
//! qualifies: `ReaderConnection` serves it to the operator alone.
//!
//! Sign-in is Codex's own `codex login --device-auth`: the reader opens `OpenAI`'s page on their own device and types
//! the code shown, and pastes nothing back. The tokens Codex leaves live only in that reader's vault slot. Every step
//! uses a new volume: the sign-in goes in, Codex runs once, the file Codex may have refreshed is written back to the
//! vault ([`Step::close`]), and the volume is removed. One step per reader at a time, so a refresh is never lost.
//!
//! Nothing here has run against `OpenAI`. The device sign-in's printed form, the shape of `auth.json` and Codex's
//! wording for a refused token come from `OpenAI`'s documentation and must be confirmed by a live sandboxed run.
//!
//! The operator's live voice (#170, Kotlin `CodexProvider.voice`, `CodexRealtime`, `CodexVoiceSession`, slice 8)
//! opens one [`Step`] with App Server's arguments ([`realtime`]), talks to the process it holds, and ends with
//! [`Step::close`], which writes any refresh back by the same rules ([`CodexProvider::voice`]).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{OwnedMutexGuard, watch};
use wordperch_agents::host::NO_ENGINE;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runs::CredentialsOutcome;
use zeroize::Zeroizing;

use super::hosting::Hosting;
use super::lines::{self, Lines};
use super::task::{Draft, TaskRequest, TaskResult};
use super::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Problem, SignIn,
};
use crate::gate::Usage;

mod containers;
mod image;
pub mod realtime;
mod stream;
mod vault;
mod voice;

pub use containers::{CodexContainers, environment, explain_arguments, login_arguments, prompt, schema};
pub use image::{archive_layout, layout, plan, qualification, unpack};
pub use stream::{
    Answer, CodexAnswer, CodexModel, DevicePrompt, INSTRUCTIONS, account, answer, classify, compact, models,
    passage_answer, prompt as device_prompt, refusal, setting_off, valid_passage,
};
pub use vault::{AeadFn, Vault};
pub use voice::VoiceSession;

pub const PROVIDER: &str = "codex";
pub const VERSION: &str = "0.177.4";
pub const BINARY: &str = "/opt/codex/codex";
pub const SCHEMA: &str = "/opt/codex/explain.schema.json";
pub const LABEL: &str = "dev.wordperch.codex.sha256";
pub const AUTH: &str = "auth.json";
/// Fits the vault's largest secret.
pub const MAX_AUTH: usize = 8192;
pub const MODELS: &str = "models_cache.json";
pub const MAX_MODELS: usize = 1 << 20;
const MAX_OUTPUT: usize = 1 << 20;
/// What a route calls Codex's own default model: no `-m` is passed, and the receipt keeps what Codex reports.
pub const DEFAULT_MODEL: &str = "Codex";
/// Where an account or workspace turns device code sign-in on, as `OpenAI`'s Codex sign-in page names it.
pub const SETTING_OFF: &str = "Device code sign-in is off for this ChatGPT account. Turn on device code login in \
ChatGPT's security settings, or for a workspace account ask its admin to allow it in the workspace's permissions, \
then try again.";

/// What went wrong with Codex (Kotlin `CodexProblem`).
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
    /// The ChatGPT account or workspace hasn't turned on device code sign-in.
    SignInSetting,
}

impl CodexProblem {
    /// Kotlin's enum name, as a failure's message prints it.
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

/// `detail` is safe for an operator: it never holds a token, code, passage or model output.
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

/// A step's failure as the provider reports it.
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

/// A sign-in's failure: the sandbox is unavailable, the setting is off, or the sign-in failed.
fn sign_in_failure(problem: &CodexFailure) -> Failure {
    let category = match problem.problem {
        CodexProblem::Sandbox => Problem::Unavailable,
        CodexProblem::SignInSetting => Problem::SignInSetting,
        _ => Problem::SignInFailed,
    };
    Failure::with(category, problem.detail.clone())
}

/// How long each step may take.
#[derive(Debug, Clone, Copy)]
pub struct Times {
    /// Until Codex shows the device code.
    pub prompt: Duration,
    /// Until the reader finishes at `OpenAI`.
    pub sign_in: Duration,
    /// One Explain.
    pub run: Duration,
    /// Waiting for a running step before signing out.
    pub disconnect: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            prompt: Duration::from_secs(30),
            sign_in: Duration::from_mins(15),
            run: Duration::from_secs(120),
            disconnect: Duration::from_secs(30),
        }
    }
}

/// The declaration routes show (Kotlin `CodexProvider.DECLARATION`).
pub fn declaration() -> Declaration {
    Declaration {
        id: "codex",
        label: "ChatGPT plan with Codex",
        recipient: "openai",
        payer: "chatgpt-plan",
        tasks: vec![Capability {
            task: "explain",
            prose: false,
        }],
        cost: "Uses your own ChatGPT plan's Codex allowance. WordPerch and your household pay nothing.",
        data_handling: "The passage goes to OpenAI through Codex under your ChatGPT account's data settings.",
        monogram: Some("CG"),
        via: None,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Inner {
    hosting: Hosting,
    vault: Vault,
    /// The qualified model, or `None` for Codex's own default. A request naming any other model is refused.
    model: Option<String>,
    times: Times,
    declaration: Declaration,
    steps: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    listed: Mutex<HashMap<String, Vec<CodexModel>>>,
}

/// The operator's ChatGPT plan through Codex.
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

    /// The model a route names in its requests: the qualified one, or [`DEFAULT_MODEL`] for Codex's own choice.
    pub fn route_model(&self) -> &str {
        self.0.model.as_deref().unwrap_or(DEFAULT_MODEL)
    }

    /// The models Codex last listed for `reader`'s plan (#241), read from its own model list after each step.
    /// Empty until the reader's first step; they hold no token or account.
    pub fn choices(&self, reader: &str) -> Vec<CodexModel> {
        lock(&self.0.listed).get(reader).cloned().unwrap_or_default()
    }

    /// The route's own model, then every model Codex listed for this reader's plan, as (id, label).
    pub fn models(&self, reader: &str) -> Vec<(String, String)> {
        let route = self.route_model();
        let own = (route.to_owned(), wordperch_domain::kotlin::take(route, 60).into_owned());
        std::iter::once(own)
            .chain(self.choices(reader).into_iter().map(|m| (m.slug, m.label)))
            .collect()
    }

    /// Opens one Codex step for `reader` (slice 8's App Server voice): their sign-in in a new volume, `arguments`
    /// started in Codex's sandbox, and the reader's step held until [`Step::close`]. A refused sign-in marks the slot.
    pub async fn step(&self, reader: &str, arguments: &[String]) -> Result<Step, Failure> {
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
    /// One step's containers: the image verified now, kept for the whole step. A refusal says why Codex can't run.
    async fn pinned(&self) -> Result<CodexContainers, CodexFailure> {
        let found = async {
            let runtime = self
                .hosting
                .runtime
                .clone()
                .ok_or_else(|| NO_ENGINE.replace("Claude", "Codex"))?;
            let image = self
                .hosting
                .verified(PROVIDER)
                .await
                .map_err(|e| e.message().to_owned())?
                .image;
            let prepare = self.hosting.prepare().await.map_err(|e| e.message().to_owned())?;
            Ok::<_, String>((runtime, image, prepare))
        };
        let (runtime, image, prepare) = found.await.map_err(|message| {
            self.hosting.runs.refused(PROVIDER, "other", &message);
            CodexFailure::new(CodexProblem::Sandbox, message)
        })?;
        CodexContainers::new(runtime, &image, &prepare, Arc::clone(&self.hosting.proxy))
    }

    /// Holds `reader`'s single step, or fails at once when one is already running.
    fn claim(&self, reader: &str) -> Result<OwnedMutexGuard<()>, Failure> {
        let step = Arc::clone(lock(&self.steps).entry(reader.to_owned()).or_default());
        step.try_lock_owned()
            .map_err(|_| Failure::with(Problem::Unavailable, "another Codex step is running for this reader"))
    }

    fn credentials(&self, outcome: CredentialsOutcome, reason: Option<&str>) {
        self.hosting.runs.credentials(PROVIDER, outcome, reason);
    }

    /// Keeps what Codex listed in `reader`'s volume, if it listed anything.
    async fn remember(&self, containers: &CodexContainers, reader: &str) {
        if let Ok(Some(bytes)) = containers.read_models(reader).await {
            let listed = models(&bytes);
            if !listed.is_empty() {
                lock(&self.listed).insert(reader.to_owned(), listed);
            }
        }
    }

    /// Hands back the sign-in a run may have refreshed, by #175's rules. The run's volume is a scratch copy that only
    /// this server reads back; the vault copy is the one that counts. The new file must be a ChatGPT sign-in for the
    /// same account, and it replaces the vault copy only if that is still exactly the one the run started from, in
    /// one transaction: a sign-in, a disconnect or the reader's own removal since then wins. Nothing is logged.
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

/// One Codex step for one reader: a volume holding their sign-in, at most one container, and the reader's step held
/// until [`Step::close`].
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

    /// The running container, once started.
    pub fn process(&self) -> Option<&Arc<ContainerProcess>> {
        self.process.as_ref()
    }

    async fn launch(&mut self, arguments: &[String]) -> Result<Arc<ContainerProcess>, CodexFailure> {
        let volume = self
            .containers
            .volume_with(&self.reader, self.stored.as_bytes())
            .await?;
        let process = Arc::new(self.containers.start(&volume, arguments).await?);
        self.process = Some(Arc::clone(&process));
        Ok(process)
    }

    /// When Codex reported the sign-in was refused, marks the reader's slot so Settings asks them to sign in again.
    pub async fn refused(&self, problem: &CodexFailure) {
        if problem.problem == CodexProblem::SignedOut {
            self.inner.vault.needs_relink(&self.reader).await;
        }
    }

    /// Ends the step: the container stopped (at once when `kill`, otherwise after 10 seconds), any refreshed sign-in
    /// written back, the listed models kept, the volume removed and the reader's step released.
    pub async fn close(mut self, kill: bool) {
        if let Some(process) = self.process.take()
            && (kill || process.wait_for(Duration::from_secs(10)).await.is_none())
        {
            process.destroy().await;
        }
        // Codex may have refreshed its tokens, even in a run that failed or was cancelled. Keep the newest.
        self.inner
            .write_back(&self.containers, &self.reader, &self.stored)
            .await;
        self.inner.remember(&self.containers, &self.reader).await;
        let _ = self.containers.remove_volume(&self.reader).await;
        self.guard.take();
    }
}

/// One Explain: the prompt in, the event stream out, within `limit`.
async fn explain(
    step: &mut Step,
    arguments: &[String],
    passage: &str,
    limit: Duration,
) -> Result<String, CodexFailure> {
    let late = || {
        CodexFailure::new(
            CodexProblem::Timeout,
            format!("Codex did not answer within {} seconds", limit.as_secs()),
        )
    };
    let body = async {
        let process = step.launch(arguments).await?;
        let stdout = process.stdout();
        if let Some(stderr) = process.stderr() {
            tokio::spawn(lines::all(stderr, 0));
        }
        let _ = process.write(prompt(passage).as_bytes()).await;
        process.close_input().await;
        let printed = match stdout {
            Some(stdout) => lines::all(stdout, MAX_OUTPUT).await,
            None => Vec::new(),
        };
        Ok(String::from_utf8_lossy(&printed).into_owned())
    };
    tokio::time::timeout(limit, body).await.unwrap_or_else(|_| Err(late()))
}

impl Inner {
    async fn run(self: Arc<Self>, request: TaskRequest, route: String) -> Result<TaskResult, Failure> {
        let reader = request.reader.clone();
        // A model the reader picked (#241) must be one Codex listed for their plan; the route's own runs as before.
        let picked = request.model.clone().filter(|m| *m != route);
        let listed = lock(&self.listed).get(&reader).cloned().unwrap_or_default();
        if picked.as_ref().is_some_and(|p| !listed.iter().any(|m| m.slug == *p)) {
            return Err(Failure::new(Problem::Unsupported));
        }
        let model = picked.or_else(|| self.model.clone());
        if request.task != "explain" || request.study.is_some() || request.passages.len() != 1 {
            return Err(Failure::new(Problem::Unsupported));
        }
        let arguments = explain_arguments(model.as_deref()).map_err(|f| failure(&f))?;
        let stored = self
            .vault
            .reveal(&reader)
            .await
            .map_err(|reason| Failure::with(Problem::SignedOut, reason))?;
        let containers = self.pinned().await.map_err(|f| failure(&f))?;
        let guard = self.claim(&reader)?;
        let step = Step::new(Arc::clone(&self), containers, &reader, stored, guard);
        // The step runs on its own task, so a reader's Stop (this future dropped) still writes back and cleans up.
        let (_stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let passage = request.passages[0].clone();
        let limit = self.times.run;
        let ran = tokio::spawn(async move { stepped(step, arguments, passage, limit, stopped).await }).await;
        let answer = ran.unwrap_or_else(|_| Err(CodexFailure::new(CodexProblem::Failed, "the step ended")));
        let answer = answer.map_err(|f| failure(&f))?;
        Ok(TaskResult {
            draft: Draft::Explanation {
                meaning: answer.answer.meaning,
                evidence: answer.answer.evidence,
            },
            usage: Usage {
                model,
                input_units: answer.input_tokens,
                output_units: answer.output_tokens,
                reference: answer.thread,
                ..Usage::default()
            },
        })
    }
}

async fn stepped(
    mut step: Step,
    arguments: Vec<String>,
    passage: String,
    limit: Duration,
    stopped: tokio::sync::oneshot::Receiver<()>,
) -> Result<CodexAnswer, CodexFailure> {
    let output = tokio::select! {
        output = explain(&mut step, &arguments, &passage, limit) => output,
        _ = stopped => Err(CodexFailure::new(CodexProblem::Cancelled, "stopped")),
    };
    let ended = matches!(
        &output,
        Err(CodexFailure {
            problem: CodexProblem::Cancelled | CodexProblem::Timeout,
            ..
        })
    );
    let answer = output.and_then(|printed| answer(&printed, &passage));
    if let Err(problem) = &answer {
        step.refused(problem).await;
    }
    // Stopping the container ends the read, so nothing is left running upstream.
    step.close(ended).await;
    answer
}

/// One reader's device sign-in in progress: its container, the volume it writes, and the reader's step.
struct Session {
    inner: Arc<Inner>,
    containers: CodexContainers,
    reader: String,
    process: Mutex<Option<Arc<ContainerProcess>>>,
    guard: Mutex<Option<OwnedMutexGuard<()>>>,
    output: Arc<Mutex<String>>,
    readers: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    ended: AtomicBool,
}

impl Session {
    async fn end(&self) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        let process = lock(&self.process).take();
        if let Some(process) = process {
            process.destroy().await;
        }
        let _ = self.containers.remove_volume(&self.reader).await;
        lock(&self.guard).take();
    }

    fn output(&self) -> String {
        lock(&self.output).clone()
    }

    /// Keeps what Codex prints on `stream`, up to 64 KiB, as Kotlin's reading threads do.
    fn collect(&self, stream: Option<tokio::io::DuplexStream>) {
        let Some(stream) = stream else { return };
        let output = Arc::clone(&self.output);
        let reading = tokio::spawn(async move {
            let mut lines = Lines::new(stream);
            while let Ok(Some(line)) = lines.next().await {
                let mut kept = lock(&output);
                if kept.len() < 65536 {
                    kept.push_str(&line);
                    kept.push('\n');
                }
            }
        });
        lock(&self.readers).push(reading);
    }

    /// Waits a moment for the reading tasks to take the last of a stopped container's output.
    async fn drained(&self) {
        let readers: Vec<_> = lock(&self.readers).drain(..).collect();
        for reading in readers {
            let _ = tokio::time::timeout(Duration::from_secs(1), reading).await;
        }
    }

    /// Starts `codex login --device-auth` and waits for its address and code.
    async fn prompt(&self) -> Result<DevicePrompt, CodexFailure> {
        let volume = self.containers.fresh_volume(&self.reader).await?;
        let process = Arc::new(self.containers.start(&volume, &login_arguments()).await?);
        *lock(&self.process) = Some(Arc::clone(&process));
        process.close_input().await;
        self.collect(process.stdout());
        self.collect(process.stderr());
        let deadline = tokio::time::Instant::now() + self.inner.times.prompt;
        loop {
            if let Some(found) = stream::prompt(&self.output()) {
                return Ok(found);
            }
            let alive = process.is_alive();
            if !alive || tokio::time::Instant::now() > deadline {
                if !alive {
                    self.drained().await;
                    if let Some(found) = stream::prompt(&self.output()) {
                        return Ok(found);
                    }
                }
                if setting_off(&self.output()) {
                    return Err(CodexFailure::new(CodexProblem::SignInSetting, SETTING_OFF));
                }
                let exit = process
                    .exit_value()
                    .map_or_else(|| "none".to_owned(), |c| c.to_string());
                return Err(CodexFailure::new(
                    CodexProblem::SignIn,
                    format!("Codex showed no device sign-in (exit {exit})"),
                ));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// The sign-in finishes by itself when Codex exits: the file it left, checked and linked in the vault.
    async fn complete(&self) -> Result<AccountStatus, CodexFailure> {
        let Some(process) = lock(&self.process).clone() else {
            return Err(CodexFailure::new(CodexProblem::SignIn, "the sign-in ended"));
        };
        let Ok(code) = tokio::time::timeout(self.inner.times.sign_in, process.wait()).await else {
            return Err(CodexFailure::new(CodexProblem::SignIn, "the device code expired"));
        };
        if code != 0 {
            self.drained().await;
            if setting_off(&self.output()) {
                return Err(CodexFailure::new(CodexProblem::SignInSetting, SETTING_OFF));
            }
            return Err(CodexFailure::new(
                CodexProblem::SignIn,
                format!("Codex reported the sign-in failed (exit {code})"),
            ));
        }
        let auth = self
            .containers
            .read_auth(&self.reader)
            .await?
            .map(Zeroizing::new)
            .ok_or_else(|| CodexFailure::new(CodexProblem::SignIn, "Codex left no sign-in"))?;
        if let Some(reason) = refusal(&auth) {
            return Err(CodexFailure::new(CodexProblem::SignIn, reason));
        }
        let compacted = compact(&auth)
            .map(Zeroizing::new)
            .ok_or_else(|| CodexFailure::new(CodexProblem::SignIn, "the sign-in file is not a JSON object"))?;
        self.inner
            .vault
            .link(&self.reader, compacted)
            .await
            .map_err(|reason| CodexFailure::new(CodexProblem::SignIn, reason))?;
        Ok(AccountStatus::Connected)
    }
}

/// The reader typed the code at `OpenAI`; nothing pasted is ever passed on.
struct DeviceSignIn {
    prompt: DevicePrompt,
    session: Arc<Session>,
    result: watch::Receiver<Option<Result<AccountStatus, Failure>>>,
    task: tokio::task::AbortHandle,
    cancelled: AtomicBool,
}

impl SignIn for DeviceSignIn {
    fn authorize_url(&self) -> &str {
        &self.prompt.url
    }

    fn domain(&self) -> &str {
        self.prompt.host()
    }

    fn user_code(&self) -> Option<&str> {
        Some(&self.prompt.code)
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        if wordperch_domain::kotlin::is_blank(pasted) {
            Ok(String::new())
        } else {
            Err(Failure::with(
                Problem::SignInCodeFormat,
                "nothing is pasted for this sign-in: type the code on OpenAI's page",
            ))
        }
    }

    fn submit(&self, _code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        let mut result = self.result.clone();
        Box::pin(async move {
            match result.wait_for(Option::is_some).await {
                Ok(done) => done.clone().unwrap_or(Err(Failure::new(Problem::Cancelled))),
                Err(_) => Err(Failure::new(Problem::Cancelled)),
            }
        })
    }

    fn finished(&self) -> Option<bool> {
        // Cancelled reads as ended at once, while the container is still being stopped.
        if self.cancelled.load(Ordering::SeqCst) {
            return Some(false);
        }
        self.result.borrow().as_ref().map(Result::is_ok)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.task.abort();
        let session = Arc::clone(&self.session);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { session.end().await });
        }
    }
}

impl Inner {
    async fn begin(self: Arc<Self>, reader: &str) -> Result<Box<dyn SignIn>, Failure> {
        let containers = self.pinned().await.map_err(|f| failure(&f))?;
        let guard = self.claim(reader)?;
        let session = Arc::new(Session {
            inner: Arc::clone(&self),
            containers,
            reader: reader.to_owned(),
            process: Mutex::default(),
            guard: Mutex::new(Some(guard)),
            output: Arc::default(),
            readers: Mutex::default(),
            ended: AtomicBool::new(false),
        });
        let prompt = match session.prompt().await {
            Ok(prompt) => prompt,
            Err(problem) => {
                session.end().await;
                return Err(sign_in_failure(&problem));
            }
        };
        let (done, result) = watch::channel(None);
        let finishing = Arc::clone(&session);
        let task = tokio::spawn(async move {
            let outcome = finishing.complete().await.map_err(|p| sign_in_failure(&p));
            finishing.end().await;
            let _ = done.send(Some(outcome));
        });
        Ok(Box::new(DeviceSignIn {
            prompt,
            session,
            result,
            task: task.abort_handle(),
            cancelled: AtomicBool::new(false),
        }))
    }

    /// Removes the vault copy and any volume. Ending the session at `OpenAI` is the reader's step in ChatGPT.
    async fn disconnect(&self, reader: &str) -> Result<Disconnection, Failure> {
        let step = Arc::clone(lock(&self.steps).entry(reader.to_owned()).or_default());
        let held = tokio::time::timeout(self.times.disconnect, step.lock_owned())
            .await
            .map_err(|_| Failure::with(Problem::Unavailable, "another Codex step is running for this reader"))?;
        self.vault.remove(reader).await;
        if let Ok(containers) = self.pinned().await {
            let _ = containers.remove_volume(reader).await;
        }
        drop(held);
        Ok(Disconnection::Removed)
    }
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
