use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::hosting::Hosting;
use super::task::{Draft, TaskRequest, TaskResult};
use super::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Problem, SignIn,
};
use crate::gate::Usage;

mod containers;
mod image;
mod session;
mod stream;

pub use containers::{
    ClaudeContainers, ClaudeRun, NONCE, Program, WORKING_DIRECTORY, environment, explain_arguments, kind, schema,
    sign_in_arguments, sign_out_arguments, status_arguments, writes,
};
pub use image::{
    BinaryRefusal, ClaudeInstall, LIBRARIES, LauncherFn, anthropic_builds, bundled_launcher, interpreter, layout, plan,
    plan_with, qualification, runtime_files, verify,
};
pub use session::{ClaudeSignIn, Transcript, account as status, exec, explain, sign_out};
pub use stream::{
    CREDENTIALS_LIMIT, CredentialsReport, account, answer, clean_code, describe_code, expected, redact,
    valid_authorize_url, valid_code,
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
    Model,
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
            Self::Model => "MODEL",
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

    pub const fn family(self) -> &'static str {
        self.alias()
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Haiku => "Haiku",
            Self::Sonnet => "Sonnet",
            Self::Opus => "Opus",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Self::Haiku => "Fastest, for quick questions.",
            Self::Sonnet => "Balanced speed and depth for most reading.",
            Self::Opus => "Most capable, for long and careful answers.",
        }
    }

    pub fn of(alias: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.alias() == alias)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeAccount {
    SignedOut,
    Plan,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub status: Duration,
    pub sign_out: Duration,
    pub address: Duration,
    pub submit: Duration,
    pub explain: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            status: Duration::from_secs(20),
            sign_out: Duration::from_secs(30),
            address: Duration::from_secs(20),
            submit: Duration::from_secs(60),
            explain: Duration::from_secs(90),
        }
    }
}

pub fn declaration() -> Declaration {
    Declaration {
        id: PROVIDER,
        label: "Claude",
        recipient: "anthropic",
        payer: "claude-plan",
        tasks: vec![Capability {
            task: "explain",
            prose: false,
        }],
        cost: "Counts against the reader's own Claude plan limits. WordPerch charges nothing.",
        data_handling: "Only the approved passage goes to Anthropic, under the reader's own Claude plan terms and settings.",
        monogram: Some("CL"),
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
        | ClaudeProblem::Model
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
        }))
    }

    pub fn models() -> Vec<(&'static str, &'static str, &'static str)> {
        ClaudeModel::ALL
            .into_iter()
            .map(|m| (m.alias(), m.label(), m.about()))
            .collect()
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
            .map_err(|f| self.refusing("other", f))?;
        let volume = containers.volume(reader).await.map_err(|f| self.refusing("other", f))?;
        Ok(Program {
            containers,
            version: facts.version,
            sha256: facts.sha256,
            volume,
            runs: Some(Arc::clone(&self.hosting.runs)),
        })
    }

    async fn session(&self, reader: &str, create: bool) -> Result<Option<Program>, Failure> {
        if !super::valid_reader(reader) {
            return Err(Failure::with(Problem::Failed, REQUIREMENT));
        }
        let unavailable = |f: ClaudeFailure| failure(&f, Problem::Unavailable);
        if !create && !self.has(reader).await.map_err(unavailable)? {
            return Ok(None);
        }
        self.program(reader).await.map(Some).map_err(unavailable)
    }

    async fn remove(&self, reader: &str) -> Result<(), ClaudeFailure> {
        let runtime = self.hosting.runtime().map_err(|e| self.sandbox("sign_out", &e))?;
        runtime
            .remove_volume(PROVIDER, reader)
            .await
            .map_err(|e| self.sandbox("sign_out", &e))
    }

    async fn run(&self, request: TaskRequest) -> Result<TaskResult, Failure> {
        let model = match &request.model {
            Some(alias) => ClaudeModel::of(alias).ok_or(Failure::new(Problem::Unsupported))?,
            None => ClaudeModel::Haiku,
        };
        if request.task != "explain" || request.study.is_some() {
            return Err(Failure::new(Problem::Unsupported));
        }
        let [passage] = request.passages.as_slice() else {
            return Err(Failure::new(Problem::Unsupported));
        };
        let program = self
            .session(&request.reader, false)
            .await?
            .ok_or(Failure::new(Problem::SignedOut))?;
        let cancelled = AtomicBool::new(false);
        let answer = explain(&program, &self.times, model, passage, &cancelled)
            .await
            .map_err(|f| failure(&f, Problem::Failed))?;
        Ok(TaskResult {
            draft: Draft::Explanation {
                meaning: answer.meaning,
                evidence: answer.evidence,
            },
            usage: Usage::default(),
        })
    }
}

fn status_of(account: ClaudeAccount) -> AccountStatus {
    match account {
        ClaudeAccount::SignedOut => AccountStatus::SignedOut,
        ClaudeAccount::Plan => AccountStatus::Connected,
        ClaudeAccount::Other => AccountStatus::OtherAccount,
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
                return Ok(Disconnection::Removed);
            };
            let after = sign_out(&program, &self.0.times).await.ok();
            if after != Some(ClaudeAccount::SignedOut) {
                return Ok(Disconnection::Unconfirmed);
            }
            self.0
                .remove(reader)
                .await
                .map_err(|f| failure(&f, Problem::Unavailable))?;
            Ok(Disconnection::Removed)
        })
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(self.0.run(request))
    }
}
