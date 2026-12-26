use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncReadExt as _;
use tokio::sync::watch;
use wordperch_agents::Error;
use wordperch_agents::host::ProxyFn;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runs::{AgentRuns, CredentialsOutcome};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_harness_api::Loaded;

use super::checks::{Changing, Known, Plugin};
use super::stream::{CREDENTIALS_LIMIT, CredentialsReport};
use super::{BINARY, ClaudeFailure, ClaudeProblem, LABEL, LAUNCH, LAUNCH_LABEL, PROVIDER};
use crate::pattern::Pattern;

pub const NONCE: &str = "WORDPERCH_RESULT_NONCE";
const STORE_CONFLICT: i64 = 3;
const GRACE: Duration = Duration::from_secs(5);
const SAVING: Duration = Duration::from_secs(65);

static IMAGE_ID: LazyLock<Pattern> = LazyLock::new(|| Pattern::new("^sha256:[0-9a-f]{64}$"));

static LOCKS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Mutex::default);

pub fn environment() -> BTreeMap<String, String> {
    [
        ("HOME", "/tmp"),
        ("CLAUDE_CONFIG_DIR", "/profile"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/var/empty"),
        ("LANG", "C.UTF-8"),
        ("LD_LIBRARY_PATH", "/lib"),
        ("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"),
        ("DISABLE_AUTOUPDATER", "1"),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

pub fn schema() -> String {
    serde_json::json!({
        "type": "object",
        "properties": {
            "meaning": {"type": "string", "minLength": 12, "maxLength": 320},
            "evidence": {"type": "string", "minLength": 4, "maxLength": 120},
        },
        "required": ["meaning", "evidence"],
        "additionalProperties": false,
    })
    .to_string()
}

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

pub fn sign_in_arguments() -> Vec<String> {
    owned(&["auth", "login", "--claudeai"])
}

pub fn sign_out_arguments() -> Vec<String> {
    owned(&["auth", "logout"])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Status,
    EarlyStatus,
    Answer,
    SignIn,
    SignOut,
    Version,
    Models,
}

impl Step {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Status | Self::EarlyStatus => "status",
            Self::Answer => "answer",
            Self::SignIn => "sign_in",
            Self::SignOut => "sign_out",
            Self::Version | Self::Models => "other",
        }
    }

    pub const fn writes(self) -> bool {
        matches!(self, Self::SignIn | Self::SignOut)
    }
}

impl From<Error> for ClaudeFailure {
    fn from(failure: Error) -> Self {
        Self::with(ClaudeProblem::Sandbox, failure.message())
    }
}

fn nonce() -> Result<String, ClaudeFailure> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| ClaudeFailure::with(ClaudeProblem::Sandbox, "no randomness"))?;
    Ok(crate::hex(&bytes))
}

#[derive(Clone)]
pub struct ClaudeContainers {
    runtime: AgentRuntime,
    pub image: String,
    prepare_image: String,
    proxy: ProxyFn,
    runs: Option<Arc<AgentRuns>>,
    fixed: Option<String>,
    direct: Vec<String>,
    known: Option<Known>,
}

impl std::fmt::Debug for ClaudeContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaudeContainers")
    }
}

impl ClaudeContainers {
    pub fn new(
        runtime: AgentRuntime,
        image: &str,
        prepare_image: &str,
        proxy: ProxyFn,
        runs: Option<Arc<AgentRuns>>,
    ) -> Result<Self, ClaudeFailure> {
        if !IMAGE_ID.is_match(image) || !IMAGE_ID.is_match(prepare_image) {
            return Err(ClaudeFailure::new(ClaudeProblem::Sandbox));
        }
        Ok(Self {
            runtime,
            image: image.to_owned(),
            prepare_image: prepare_image.to_owned(),
            proxy,
            runs,
            fixed: None,
            direct: Vec::new(),
            known: None,
        })
    }

    #[must_use]
    pub fn reaching(mut self, address: &str) -> Self {
        self.direct = vec![address.to_owned()];
        self
    }

    #[must_use]
    pub(super) fn knowing(mut self, known: Known) -> Self {
        self.known = Some(known);
        self
    }

    #[must_use]
    pub fn fixed_nonce(mut self, nonce: &str) -> Self {
        self.fixed = Some(nonce.to_owned());
        self
    }

    pub fn runtime(&self) -> &AgentRuntime {
        &self.runtime
    }

    pub async fn has_volume(&self, reader: &str) -> Result<bool, ClaudeFailure> {
        self.runtime
            .has_volume(PROVIDER, reader)
            .await
            .map_err(ClaudeFailure::from)
    }

    pub async fn volume(&self, reader: &str) -> Result<String, ClaudeFailure> {
        self.runtime
            .volume(PROVIDER, reader, &self.prepare_image)
            .await
            .map_err(ClaudeFailure::from)
    }

    pub async fn remove_volume(&self, reader: &str) -> Result<(), ClaudeFailure> {
        self.runtime
            .remove_volume(PROVIDER, reader)
            .await
            .map_err(ClaudeFailure::from)
    }

    pub async fn sandbox_run(
        &self,
        volume: &str,
        step: Step,
        arguments: &[String],
        nonce: &str,
    ) -> Result<Run, ClaudeFailure> {
        let network = self
            .runtime
            .internal_network(PROVIDER)
            .await
            .map_err(ClaudeFailure::from)?;
        let proxy = (self.proxy)(PROVIDER.to_owned()).await.map_err(ClaudeFailure::from)?;
        let list: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let mut run = Run::new(Role::Agent, &self.image, &list, PROVIDER);
        run.environment = environment();
        if step.writes() {
            run.entrypoint = Some(vec![BINARY.to_owned()]);
        } else {
            run.entrypoint = Some(vec![LAUNCH.to_owned(), "run".to_owned()]);
            run.environment.insert(NONCE.to_owned(), nonce.to_owned());
            run.volume_read_only = true;
        }
        run.volume = Some(volume.to_owned());
        if step != Step::EarlyStatus {
            run.network = Network::internal(&network, &proxy, self.direct.clone())
                .map_err(|e| ClaudeFailure::with(ClaudeProblem::Sandbox, e.0))?;
        }
        run.memory_mib = 2048;
        run.processes = 256;
        Ok(run)
    }

    pub async fn start(
        &self,
        sha256: &str,
        volume: &str,
        step: Step,
        arguments: &[String],
    ) -> Result<ClaudeRun, ClaudeFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(ClaudeFailure::from)?;
        if labels.get(LABEL).map(String::as_str) != Some(sha256) {
            return Err(ClaudeFailure::with(
                ClaudeProblem::Sandbox,
                "The Claude image does not hold the verified program",
            ));
        }
        if step.writes() {
            let run = self.sandbox_run(volume, step, arguments, "").await?;
            let process = self.runtime.start(&run).await.map_err(ClaudeFailure::from)?;
            return Ok(ClaudeRun::new(Arc::new(process), None));
        }
        if !labels.contains_key(LAUNCH_LABEL) {
            return Err(ClaudeFailure::with(
                ClaudeProblem::Sandbox,
                "This Claude image can't keep sign-ins read-only. Update it from Admin",
            ));
        }
        let nonce = match &self.fixed {
            Some(fixed) => fixed.clone(),
            None => nonce()?,
        };
        let run = self.sandbox_run(volume, step, arguments, &nonce).await?;
        let process = Arc::new(self.runtime.start(&run).await.map_err(ClaudeFailure::from)?);
        let settled = self.report(&process, volume, &nonce);
        Ok(ClaudeRun::new(process, Some(settled)))
    }

    fn report(&self, process: &Arc<ContainerProcess>, volume: &str, nonce: &str) -> watch::Receiver<bool> {
        let (done, settled) = watch::channel(false);
        let marker = format!("wordperch-result {nonce} ").into_bytes();
        let (process, containers, volume) = (Arc::clone(process), self.clone(), volume.to_owned());
        let stderr = process.stderr();
        tokio::spawn(async move {
            let report = match stderr {
                Some(stderr) => reported(stderr, &marker).await,
                None => None,
            };
            process.wait().await;
            if let Some(report) = report {
                containers.settle(&volume, &report).await;
            }
            let _ = done.send(true);
        });
        settled
    }

    async fn settle(&self, volume: &str, report: &CredentialsReport) {
        let outcome = self.write_back(volume, report).await;
        if outcome != CredentialsOutcome::Refreshed
            && let Some(known) = &self.known
        {
            known.forget();
        }
        if let Some(runs) = &self.runs {
            runs.credentials(PROVIDER, outcome, report.problem());
        }
    }

    async fn write_back(&self, volume: &str, report: &CredentialsReport) -> CredentialsOutcome {
        if report.problem().is_some() {
            return CredentialsOutcome::Rejected;
        }
        let lock = Arc::clone(
            LOCKS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(volume.to_owned())
                .or_default(),
        );
        let _held = lock.lock().await;
        let mut run = Run::new(Role::Agent, &self.image, &["store", &report.from], PROVIDER);
        run.entrypoint = Some(vec![LAUNCH.to_owned()]);
        run.environment = [("HOME", "/tmp"), ("LANG", "C.UTF-8")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        run.volume = Some(volume.to_owned());
        run.memory_mib = 64;
        run.processes = 16;
        let Ok(process) = self.runtime.start(&run).await else {
            return CredentialsOutcome::Failed;
        };
        drain(&process);
        let written = process.write(report.credentials.as_bytes()).await;
        process.close_input().await;
        let outcome = match (written, process.wait_for(Duration::from_secs(60)).await) {
            (Ok(()), Some(0)) => CredentialsOutcome::Refreshed,
            (Ok(()), Some(STORE_CONFLICT)) => CredentialsOutcome::Discarded,
            _ => CredentialsOutcome::Failed,
        };
        process.destroy().await;
        outcome
    }
}

pub(crate) fn drain(process: &ContainerProcess) {
    for stream in [process.stdout(), process.stderr()].into_iter().flatten() {
        tokio::spawn(super::super::lines::all(stream, 0));
    }
}

async fn reported(mut stderr: tokio::io::DuplexStream, marker: &[u8]) -> Option<CredentialsReport> {
    let mut report = None;
    let mut line = zeroize::Zeroizing::new(Vec::new());
    let mut buffer = [0u8; 8192];
    let mut check = |line: &mut Vec<u8>| {
        if line.len() > marker.len()
            && let Some(rest) = line.strip_prefix(marker)
        {
            report = std::str::from_utf8(rest).ok().and_then(CredentialsReport::parse);
        }
        line.clear();
    };
    loop {
        let read = match stderr.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(n) => buffer.get(..n).unwrap_or(&buffer),
        };
        for byte in read {
            if *byte == b'\n' {
                check(&mut line);
            } else if line.len() <= 2 * CREDENTIALS_LIMIT {
                line.push(*byte);
            }
        }
    }
    check(&mut line);
    buffer.fill(0);
    report
}

pub struct ClaudeRun {
    process: Arc<ContainerProcess>,
    settled: Option<watch::Receiver<bool>>,
}

impl std::fmt::Debug for ClaudeRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaudeRun(redacted)")
    }
}

impl ClaudeRun {
    fn new(process: Arc<ContainerProcess>, settled: Option<watch::Receiver<bool>>) -> Self {
        Self { process, settled }
    }

    pub fn process(&self) -> &Arc<ContainerProcess> {
        &self.process
    }

    pub async fn wait(&self) -> i64 {
        let code = self.process.wait().await;
        if let Some(settled) = &self.settled {
            drop(settled.clone().wait_for(|done| *done).await);
        }
        code
    }

    pub fn is_alive(&self) -> bool {
        self.process.is_alive() || self.settled.as_ref().is_some_and(|s| !*s.borrow())
    }

    pub async fn close(&self) {
        end(&self.process, self.settled.clone()).await;
    }
}

async fn end(process: &ContainerProcess, settled: Option<watch::Receiver<bool>>) {
    if process.is_alive() && settled.is_some() {
        let _ = process.stop(GRACE).await;
        let _ = tokio::time::timeout(SAVING, settle(settled)).await;
    }
    process.destroy().await;
}

impl Drop for ClaudeRun {
    fn drop(&mut self) {
        if self.process.is_alive()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            let process = Arc::clone(&self.process);
            let settled = self.settled.clone();
            handle.spawn(async move { end(&process, settled).await });
        }
    }
}

#[derive(Clone)]
pub struct Program {
    pub containers: ClaudeContainers,
    pub version: String,
    pub sha256: String,
    pub volume: String,
    pub harness: Arc<Loaded>,
    pub runs: Option<Arc<AgentRuns>>,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecordedClaude(redacted)")
    }
}

fn until_it_ends(changing: Changing, process: &Arc<ContainerProcess>) {
    let process = Arc::clone(process);
    tokio::spawn(async move {
        process.wait().await;
        drop(changing);
    });
}

async fn settle(settled: Option<watch::Receiver<bool>>) {
    if let Some(mut settled) = settled {
        drop(settled.wait_for(|done| *done).await);
    }
}

impl Program {
    #[must_use]
    pub fn reaching(&self, address: &str) -> Self {
        Self {
            containers: self.containers.clone().reaching(address),
            ..self.clone()
        }
    }

    pub(super) fn plugin(&self) -> Plugin {
        Arc::<Loaded>::clone(&self.harness)
    }

    pub(super) fn known(&self) -> Option<&Known> {
        self.containers.known.as_ref()
    }

    pub async fn start(&self, step: Step, arguments: &[String]) -> Result<ClaudeRun, ClaudeFailure> {
        let kind = step.name();
        let changing = self.known().filter(|_| step.writes()).map(Known::changing);
        let started = self.containers.start(&self.sha256, &self.volume, step, arguments).await;
        if let (Some(changing), Ok(run)) = (changing, &started) {
            until_it_ends(changing, run.process());
        }
        let Some(runs) = &self.runs else {
            return started;
        };
        match &started {
            Err(failure) => runs.refused(
                PROVIDER,
                kind,
                failure.detail.as_deref().unwrap_or("Claude could not start"),
            ),
            Ok(run) => {
                let handle = runs.started(PROVIDER, kind);
                let (runs, process, settled) = (Arc::clone(runs), Arc::clone(&run.process), run.settled.clone());
                tokio::spawn(async move {
                    let code = process.wait().await;
                    settle(settled).await;
                    runs.exited(&handle, Some(code));
                });
            }
        }
        started
    }
}
