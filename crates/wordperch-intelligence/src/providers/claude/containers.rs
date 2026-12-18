//! Claude's containers on the agent runtime (Kotlin `ClaudeContainers`, `ClaudeProcess`, `ReportingProcess` and the
//! run ledger of `AgentClaude`, #154, #175). Each run is a new `AGENT` container from the verified image with this
//! reader's volume at `/profile`, on Claude's internal network, with the egress proxy as its only way out.
//!
//! Only Claude's own sign-in and sign-out write the reader's volume. Every other run mounts it read-only and runs
//! Claude through the image's launcher on a copy that goes with the container; the launcher reports a refreshed
//! sign-in on standard error behind a per-run marker, and only this server reads it and writes it back.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use regex::Regex;
use tokio::io::AsyncReadExt as _;
use tokio::sync::watch;
use wordperch_agents::Error;
use wordperch_agents::host::ProxyFn;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runs::{AgentRuns, CredentialsOutcome};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};

use super::stream::{CREDENTIALS_LIMIT, CredentialsReport};
use super::{BINARY, ClaudeFailure, ClaudeModel, ClaudeProblem, LABEL, LAUNCH, LAUNCH_LABEL, PROVIDER};
use crate::providers::codex::INSTRUCTIONS;

/// Carries the launcher's report marker. Claude itself never sees it.
pub const NONCE: &str = "WORDPERCH_RESULT_NONCE";
/// `launch store` refused because the volume holds another sign-in than the run started from.
const STORE_CONFLICT: i64 = 3;
/// Where Claude runs, as it reports it.
pub const WORKING_DIRECTORY: &str = "/work";

#[allow(clippy::expect_used, reason = "fixed pattern")]
static IMAGE_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("^sha256:[0-9a-f]{64}$").expect("pattern"));

/// Write-backs to one volume never overlap here; the launcher's lock covers the rest.
static LOCKS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Mutex::default);

/// Inside the container. Nothing is inherited: no API key, token, alternate endpoint, cloud provider or browser. The
/// sandbox adds `HTTPS_PROXY`, pointing at the egress proxy.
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

/// The answer schema, as Kotlin's `buildJsonObject` prints it.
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

/// Every customization source off: built-in tools, MCP, hooks, skills and commands, settings files, memory.
pub fn explain_arguments(model: ClaudeModel) -> Vec<String> {
    let mut arguments = owned(&[
        "--print",
        "--input-format",
        "text",
        "--output-format",
        "stream-json",
        "--verbose",
        "--tools",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--setting-sources",
        "",
        "--settings",
        r#"{"disableAllHooks":true}"#,
        "--safe-mode",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--no-chrome",
        "--permission-mode",
        "dontAsk",
        "--permission-prompts",
        "none",
        "--model",
        model.alias(),
        "--effort",
        "low",
        "--system-prompt",
        INSTRUCTIONS,
        "--json-schema",
    ]);
    arguments.push(schema());
    arguments
}

pub fn status_arguments() -> Vec<String> {
    owned(&["auth", "status", "--json"])
}

pub fn sign_in_arguments() -> Vec<String> {
    owned(&["auth", "login", "--claudeai"])
}

pub fn sign_out_arguments() -> Vec<String> {
    owned(&["auth", "logout"])
}

/// Only Claude's own sign-in and sign-out may write a reader's volume.
pub fn writes(arguments: &[String]) -> bool {
    arguments == sign_in_arguments() || arguments == sign_out_arguments()
}

/// What a run of Claude's was for, from its own fixed arguments (`AgentRuns.claudeKind`).
pub fn kind(arguments: &[String]) -> &'static str {
    if arguments == status_arguments() {
        "status"
    } else if arguments == sign_in_arguments() {
        "sign_in"
    } else if arguments == sign_out_arguments() {
        "sign_out"
    } else if arguments.first().map(String::as_str) == Some("--print") {
        "explain"
    } else {
        "other"
    }
}

#[allow(clippy::needless_pass_by_value, reason = "passed to map_err")]
pub(crate) fn sandboxed(failure: Error) -> ClaudeFailure {
    ClaudeFailure::with(ClaudeProblem::Sandbox, failure.message())
}

fn nonce() -> Result<String, ClaudeFailure> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| ClaudeFailure::with(ClaudeProblem::Sandbox, "no randomness"))?;
    Ok(crate::providers::hex(&bytes))
}

/// Claude's containers from one verified image. `prepare_image` holds `/bin/sh` for the volume's ownership step.
/// `runs` hears what became of each refreshed sign-in (never the file).
#[derive(Clone)]
pub struct ClaudeContainers {
    runtime: AgentRuntime,
    pub image: String,
    prepare_image: String,
    proxy: ProxyFn,
    runs: Option<Arc<AgentRuns>>,
    /// Tests only: the marker every run uses, so a scripted launcher can print its report.
    fixed: Option<String>,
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
        })
    }

    /// Tests only: every run's report marker is `nonce`, instead of a new random one.
    #[must_use]
    pub fn fixed_nonce(mut self, nonce: &str) -> Self {
        self.fixed = Some(nonce.to_owned());
        self
    }

    pub fn runtime(&self) -> &AgentRuntime {
        &self.runtime
    }

    pub async fn has_volume(&self, reader: &str) -> Result<bool, ClaudeFailure> {
        self.runtime.has_volume(PROVIDER, reader).await.map_err(sandboxed)
    }

    pub async fn volume(&self, reader: &str) -> Result<String, ClaudeFailure> {
        self.runtime
            .volume(PROVIDER, reader, &self.prepare_image)
            .await
            .map_err(sandboxed)
    }

    pub async fn remove_volume(&self, reader: &str) -> Result<(), ClaudeFailure> {
        self.runtime.remove_volume(PROVIDER, reader).await.map_err(sandboxed)
    }

    /// The exact container one run uses. Nothing here comes from a reader or the model.
    pub async fn sandbox_run(&self, volume: &str, arguments: &[String], nonce: &str) -> Result<Run, ClaudeFailure> {
        let network = self.runtime.internal_network(PROVIDER).await.map_err(sandboxed)?;
        let proxy = (self.proxy)(PROVIDER.to_owned()).await.map_err(sandboxed)?;
        let list: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let mut run = Run::new(Role::Agent, &self.image, &list, PROVIDER);
        run.environment = environment();
        if writes(arguments) {
            run.entrypoint = Some(vec![BINARY.to_owned()]);
        } else {
            run.entrypoint = Some(vec![LAUNCH.to_owned(), "run".to_owned()]);
            run.environment.insert(NONCE.to_owned(), nonce.to_owned());
            run.volume_read_only = true;
        }
        run.volume = Some(volume.to_owned());
        run.network = Network::internal(&network, &proxy, Vec::new())
            .map_err(|e| ClaudeFailure::with(ClaudeProblem::Sandbox, e.0))?;
        run.memory_mib = 2048;
        run.processes = 256;
        Ok(run)
    }

    /// Starts one run from an image that must hold the program verified as `sha256`.
    pub async fn start(&self, sha256: &str, volume: &str, arguments: &[String]) -> Result<ClaudeRun, ClaudeFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(sandboxed)?;
        if labels.get(LABEL).map(String::as_str) != Some(sha256) {
            return Err(ClaudeFailure::with(
                ClaudeProblem::Sandbox,
                "The Claude image does not hold the verified program",
            ));
        }
        if writes(arguments) {
            let run = self.sandbox_run(volume, arguments, "").await?;
            let process = self.runtime.start(&run).await.map_err(sandboxed)?;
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
        let run = self.sandbox_run(volume, arguments, &nonce).await?;
        let process = Arc::new(self.runtime.start(&run).await.map_err(sandboxed)?);
        let settled = self.report(&process, volume, &nonce);
        Ok(ClaudeRun::new(process, Some(settled)))
    }

    /// Takes the launcher's report out of standard error and, once the container has ended, writes it back.
    fn report(&self, process: &Arc<ContainerProcess>, volume: &str, nonce: &str) -> watch::Receiver<bool> {
        let (done, settled) = watch::channel(false);
        let marker = format!("wordperch-result {nonce} ").into_bytes();
        let (process, containers, volume) = (Arc::clone(process), self.clone(), volume.to_owned());
        // Taken now, before anyone else can read it: the report never passes through.
        let stderr = process.stderr();
        tokio::spawn(async move {
            let report = match stderr {
                Some(stderr) => reported(stderr, &marker).await,
                None => None,
            };
            process.wait().await;
            // Claude may have rotated the token before failing, so a failed run's report counts too.
            if let Some(report) = report {
                containers.settle(&volume, &report).await;
            }
            let _ = done.send(true);
        });
        settled
    }

    async fn settle(&self, volume: &str, report: &CredentialsReport) {
        let Some(runs) = &self.runs else {
            let _ = self.write_back(volume, report).await;
            return;
        };
        match report.problem() {
            Some(problem) => runs.credentials(PROVIDER, CredentialsOutcome::Rejected, Some(problem)),
            None => runs.credentials(PROVIDER, self.write_back(volume, report).await, None),
        }
    }

    /// Replaces the sign-in in `volume` with the report's, only if the volume still holds the file the run started
    /// from: `launch store <from>` exits 3 when it doesn't (#175).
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

/// Reads both outputs to their end, so the program never blocks on them.
pub(crate) fn drain(process: &ContainerProcess) {
    for stream in [process.stdout(), process.stderr()].into_iter().flatten() {
        tokio::spawn(super::super::lines::all(stream, 0));
    }
}

/// Standard error read to its end; the report behind `marker`, if the launcher printed one.
async fn reported(mut stderr: tokio::io::DuplexStream, marker: &[u8]) -> Option<CredentialsReport> {
    let mut report = None;
    let mut line = zeroize::Zeroizing::new(Vec::new());
    let mut buffer = [0u8; 8192];
    let mut check = |line: &mut Vec<u8>| {
        if line.len() > marker.len() && line.starts_with(marker) {
            report = std::str::from_utf8(&line[marker.len()..])
                .ok()
                .and_then(CredentialsReport::parse);
        }
        line.clear();
    };
    loop {
        let read = match stderr.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(n) => &buffer[..n],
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

/// One started Claude program. Dropped or closed while it runs, its container is killed.
pub struct ClaudeRun {
    process: Arc<ContainerProcess>,
    /// For a read-only run: set once its refreshed sign-in has been settled.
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

    /// The exit code once the container has ended and any refreshed sign-in was written back.
    pub async fn wait(&self) -> i64 {
        let code = self.process.wait().await;
        if let Some(settled) = &self.settled {
            let _ = settled.clone().wait_for(|done| *done).await;
        }
        code
    }

    pub fn is_alive(&self) -> bool {
        self.process.is_alive() || self.settled.as_ref().is_some_and(|s| !*s.borrow())
    }

    pub async fn close(&self) {
        self.process.destroy().await;
    }
}

impl Drop for ClaudeRun {
    fn drop(&mut self) {
        if self.process.is_alive()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            let process = Arc::clone(&self.process);
            handle.spawn(async move { process.destroy().await });
        }
    }
}

/// The program a verified image holds, by the version and digest recorded when it was built, with one reader's
/// volume (Kotlin `RecordedClaude` within `AgentClaude.runtime`). Each start is recorded in the owner's ledger.
#[derive(Clone)]
pub struct Program {
    pub containers: ClaudeContainers,
    pub version: String,
    pub sha256: String,
    pub volume: String,
    pub runs: Option<Arc<AgentRuns>>,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecordedClaude(redacted)")
    }
}

impl Program {
    pub async fn start(&self, arguments: &[String]) -> Result<ClaudeRun, ClaudeFailure> {
        let kind = kind(arguments);
        let started = self.containers.start(&self.sha256, &self.volume, arguments).await;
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
                    if let Some(mut settled) = settled {
                        let _ = settled.wait_for(|done| *done).await;
                    }
                    runs.exited(&handle, Some(code));
                });
            }
        }
        started
    }
}
