//! OpenCode, the harness readers' OpenRouter keys run through (Kotlin `OpenCode.kt`, `OpenCodeProvider.kt`, #157),
//! on the agent runtime. Each task runs two containers on the provider's internal network and removes both
//! afterwards:
//!
//! - **The key relay** (`tools/dev/opencode/relay`). The server writes the reader's key to its standard input and
//!   closes it, so the key never sits in a file, an image, a container's settings or its arguments, and OpenCode
//!   never holds it (#162). The relay pins the one model and replaces the routing fields of every completion with
//!   the server's own (#160), reaches OpenRouter only through the egress proxy, and logs each completion's
//!   generation id and usage (#159).
//! - **OpenCode** itself, unmodified, speaking ACP on standard input and output. Its only proxy is the relay, which
//!   refuses `CONNECT`. Every tool, MCP server, skill, plugin and integration is denied.
//!
//! Kotlin's allowlist tasks (WordPerch's tools in a third container) are never constructed for a reader and are not
//! ported.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;
use wordperch_agents::host::{Env, OPENCODE_WAITING, lazy_image};
use wordperch_agents::images::{ImageLayout, PROGRAM_LABEL, ProgramSource};
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{AGENT_USER, Network, Role, Run};
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::tar::{self, TarEntry};
use wordperch_agents::updates::HarnessPlan;

use super::hosting::Hosting;
use super::lines::Lines;
use super::router::{self, Answer, Decimal, OpenRouter, Prepared, Secret};
use super::task::{TaskRequest, TaskResult};
use super::{AccountProvider, AccountStatus, BoxFuture, Declaration, Disconnection, Failure, Problem, SignIn};
use crate::gate::Usage;

/// The provider whose network, proxy and containers these are: readers' OpenRouter keys.
pub const PROVIDER: &str = "openrouter";
/// The recipe's program, which names its image, its update record and its runs.
pub const PROGRAM: &str = "opencode";
/// The release the recipe names (`OpenCodeRelease.VERSION`).
pub const VERSION: &str = "2.5.1";
/// The unmodified program inside the image.
pub const BINARY: &str = "/opt/opencode/opencode";
pub const LABEL: &str = "dev.wordperch.opencode.sha256";
const MAX_BINARY: usize = 512 << 20;
/// The C library OpenCode links, as Claude's image holds it (`ClaudeImage.LIBRARIES`).
const LIBRARIES: [&str; 5] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1"];
/// How long one task may take, in seconds.
pub const SECONDS: u64 = 180;

/// The key relay's port, program and label.
pub mod relay {
    pub const PORT: u16 = 8080;
    pub const BINARY: &str = "/relay";
    pub const LABEL: &str = "dev.wordperch.relay.sha256";
    pub const COMPLETIONS: [&str; 3] = ["/api/v1/chat/completions", "/api/v1/completions", "/api/v1/responses"];
    /// How long the relay has, once stopped, to finish the requests in flight before the engine kills it (#270). Its
    /// own limit (`-drain`, five seconds) is shorter.
    pub const GRACE: std::time::Duration = std::time::Duration::from_secs(10);
    /// The line a relay that finished every request writes last, before it exits.
    pub const DRAINED: &str = "drained";
    /// Why an outcome can't be known when the relay's log did not end with [`DRAINED`].
    pub const UNDRAINED: &str = "The key relay's log did not end";
}

/// How long the relay's log may take to end once the relay has stopped.
const LOG_END: Duration = Duration::from_secs(5);

/// What went wrong with OpenCode's containers (`OpenCodeProblem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenCodeProblem {
    Sandbox,
    Model,
    Tool,
    Relay,
    Failed,
    Cancelled,
    Timeout,
    /// OpenRouter answered a completion with 429, and the run was stopped rather than left to OpenCode's retries.
    Busy,
}

/// `detail` is safe for an operator: it never holds a key, passage or model output. `relay` is what the key relay
/// logged before the run ended.
#[derive(Debug, Clone)]
pub struct OpenCodeFailure {
    pub problem: OpenCodeProblem,
    pub detail: String,
    pub relay: Vec<RelayLine>,
}

impl OpenCodeFailure {
    fn new(problem: OpenCodeProblem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: detail.into(),
            relay: Vec::new(),
        }
    }
}

fn sandbox(error: &wordperch_agents::Error) -> OpenCodeFailure {
    OpenCodeFailure::new(OpenCodeProblem::Sandbox, error.message())
}

/// One line the relay wrote: a request it answered or refused, a generation record, or its start. Never text.
#[derive(Clone)]
pub struct RelayLine(router::Object);

impl std::fmt::Debug for RelayLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RelayLine({:?}, {:?})", self.event(), self.path())
    }
}

impl RelayLine {
    pub fn parse(line: &str) -> Option<Self> {
        router::object(line).map(Self)
    }

    pub fn event(&self) -> Option<String> {
        router::text(&self.0, "event")
    }

    pub fn path(&self) -> Option<String> {
        router::text(&self.0, "path")
    }

    pub fn decision(&self) -> Option<String> {
        router::text(&self.0, "decision")
    }

    /// `longOrNull`: a number, or a string holding one.
    pub fn status(&self) -> Option<i64> {
        let raw = self.0.get("status")?.get().trim();
        let content = if raw.starts_with('"') {
            serde_json::from_str::<String>(raw).ok()?
        } else {
            raw.to_owned()
        };
        content.parse().ok()
    }

    pub fn generation(&self) -> Option<String> {
        router::text(&self.0, "generation")
    }

    pub fn outcome(&self) -> Option<String> {
        router::text(&self.0, "outcome")
    }

    pub fn usage(&self) -> Option<router::Object> {
        router::field_object(&self.0, "usage")
    }

    /// A completion request OpenCode made through the relay.
    pub fn completion(&self) -> bool {
        self.event().is_none()
            && self.path().is_some_and(|p| relay::COMPLETIONS.contains(&p.as_str()))
            && router::text(&self.0, "method").as_deref() == Some("POST")
    }
}

/// What one OpenCode task returned: the answer's text and every line the relay logged for it.
#[derive(Debug, Clone)]
pub struct OpenCodeOutcome {
    pub text: String,
    pub relay: Vec<RelayLine>,
}

impl OpenCodeOutcome {
    /// The completions the relay forwarded.
    pub fn completions(&self) -> Vec<&RelayLine> {
        self.relay
            .iter()
            .filter(|l| l.completion() && l.decision().as_deref() == Some("allow"))
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// OpenCode's fixed settings.

/// WordPerch's own provider id in OpenCode: its one model is the session's only model (#160).
pub const CONFIG_PROVIDER: &str = "wordperch";
/// OpenCode sends this in place of a key. The relay drops it and adds the reader's.
pub const PLACEHOLDER: &str = "wordperch-relay-adds-the-key";
const PACKAGE: &str = "@opencode/ai/providers/openrouter";
const HIDDEN_AGENTS: [&str; 6] = ["title", "summary", "compaction", "explore", "general", "plan"];
/// Every policy action OpenCode 2.5.1 knows, except provider use, which `enabled_providers` sets.
const DENIED: [&str; 10] = [
    "tool.use",
    "mcp.use",
    "skill.use",
    "plugin.use",
    "websearch.use",
    "integration.connect",
    "integration.use",
    "experimental.tool.auto",
    "experimental.permission.save",
    "experimental.server.pair",
];

fn model_shaped(model: &str) -> bool {
    let Some((vendor, rest)) = model.split_once('/') else {
        return false;
    };
    let (name, variant) = rest.split_once(':').map_or((rest, None), |(n, v)| (n, Some(v)));
    let part = |p: &str| {
        p.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
            && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    part(vendor)
        && part(name)
        && variant.is_none_or(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// `http://<IPv4>:8080/api/v1`: the relay is reached only at its internal address.
fn relay_shaped(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let Some(address) = rest.strip_suffix(&format!(":{}/api/v1", relay::PORT)) else {
        return false;
    };
    ipv4(address)
}

fn ipv4(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The session model OpenCode reports: the provider's id and the reader's one model.
pub fn session_model(model: &str) -> String {
    format!("{CONFIG_PROVIDER}/{model}")
}

/// Deny-all (`OpenCodeConfig.config` without tools). Policies are the hard layer under the permission rules.
pub fn config(model: &str, relay: &str) -> Result<Value, &'static str> {
    if !model_shaped(model) {
        return Err("model");
    }
    if !relay_shaped(relay) {
        return Err("the relay is reached only at its internal address");
    }
    let mut policies: Vec<Value> = DENIED
        .iter()
        .map(|a| json!({"action": a, "resource": "*", "effect": "deny"}))
        .collect();
    // The model provider is itself an integration: deny-all would leave no model.
    policies.push(json!({"action": "integration.use", "resource": CONFIG_PROVIDER, "effect": "allow"}));
    let agents: Map<String, Value> = HIDDEN_AGENTS
        .iter()
        .map(|a| ((*a).to_owned(), json!({"disabled": true})))
        .collect();
    Ok(json!({
        "model": session_model(model),
        "permissions": [{"action": "*", "resource": "*", "effect": "deny"}],
        "providers": {CONFIG_PROVIDER: {
            "name": "WordPerch",
            "package": PACKAGE,
            "settings": {"apiKey": PLACEHOLDER, "baseURL": relay},
            "models": {model: {"name": model}},
        }},
        "enabled_providers": [CONFIG_PROVIDER],
        "update": "disable",
        "share": "disabled",
        "formatter": false,
        "snapshots": false,
        "plugins": [],
        "instructions": [],
        "agents": agents,
        "policies": policies,
    }))
}

/// Inside the container. Nothing is inherited; the sandbox adds the proxy, which is the relay.
pub fn environment(model: &str, relay: &str) -> Result<BTreeMap<String, String>, &'static str> {
    let config = config(model, relay)?.to_string();
    let pairs = [
        ("HOME", "/tmp"),
        ("XDG_CONFIG_HOME", "/tmp/.config"),
        ("XDG_DATA_HOME", "/tmp/.local/share"),
        ("XDG_STATE_HOME", "/tmp/.local/state"),
        ("XDG_CACHE_HOME", "/tmp/.cache"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/opt/opencode"),
        // The image's C library is in /lib, which a Nix-built loader doesn't search by default.
        ("LD_LIBRARY_PATH", "/lib"),
        ("LANG", "C.UTF-8"),
        ("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"),
        ("OPENCODE_DISABLE_PROJECT_CONFIG", "1"),
        ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE_SKILLS", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE_PROMPT", "1"),
        ("OPENCODE_DISABLE_FILEWATCHER", "1"),
    ];
    let mut out: BTreeMap<String, String> = pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    out.insert("OPENCODE_CONFIG_CONTENT".into(), config);
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------
// Images.

/// The one program in the release archive: a gzip'd tar holding exactly the regular file `opencode`.
pub fn unpack(archive: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let mut tar = Vec::new();
    let limit = u64::try_from(MAX_BINARY + (1 << 20)).unwrap_or(u64::MAX);
    flate2::read::GzDecoder::new(archive)
        .take(limit)
        .read_to_end(&mut tar)
        .map_err(|_| "The OpenCode archive is not a gzip'd tar".to_owned())?;
    let files = tar::read(&tar, MAX_BINARY).map_err(|r| r.0)?;
    match files.as_slice() {
        [program] if program.path == "opencode" => Ok(program.bytes.clone()),
        _ => Err("The OpenCode archive does not hold exactly one OpenCode program".to_owned()),
    }
}

fn entry(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<TarEntry, String> {
    TarEntry::new(path, bytes, mode).map_err(|r| r.0)
}

fn file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// OpenCode's image around `binary`: the C library from `glibc`, a trust store and a user entry.
pub fn layout(glibc: &Path, trust_store: &Path, binary: Vec<u8>) -> Result<ImageLayout, String> {
    let digest = wordperch_agents::sha256(&binary);
    let folders = [
        "lib",
        "lib64",
        "etc",
        "etc/ssl",
        "etc/ssl/certs",
        "opt",
        "opt/opencode",
        "profile",
        "work",
        "tmp",
        "var",
        "var/empty",
    ];
    let mut files = Vec::new();
    for folder in folders {
        files.push(entry(folder, None, if folder == "tmp" { 0x3ff } else { 0x1ed })?);
    }
    files.push(entry(
        "lib64/ld-linux-x86-64.so.2",
        Some(file(&glibc.join("ld-linux-x86-64.so.2"))?),
        0x1ed,
    )?);
    for library in LIBRARIES {
        files.push(entry(
            &format!("lib/{library}"),
            Some(file(&glibc.join(library))?),
            0x1ed,
        )?);
    }
    files.push(entry(BINARY.trim_start_matches('/'), Some(binary), 0x1ed)?);
    files.push(entry(
        "etc/ssl/certs/ca-certificates.crt",
        Some(file(trust_store)?),
        0x1a4,
    )?);
    files.push(entry(
        "etc/passwd",
        Some(b"opencode:x:1000:1000::/tmp:/nonexistent\n".to_vec()),
        0x1a4,
    )?);
    files.push(entry("etc/group", Some(b"opencode:x:1000:\n".to_vec()), 0x1a4)?);
    let mut layout = ImageLayout::new(files, vec![BINARY.to_owned()]);
    layout.labels.insert(LABEL.to_owned(), digest);
    Ok(layout)
}

/// The container that only reports OpenCode's version: no network, no relay, no volume, no key.
pub fn version_run(image: &str) -> Run {
    let mut run = Run::new(Role::Agent, image, &["--version"], PROVIDER);
    run.entrypoint = Some(vec![BINARY.to_owned()]);
    run.environment = [
        ("HOME", "/tmp"),
        ("PATH", "/opt/opencode"),
        ("LD_LIBRARY_PATH", "/lib"),
        ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    run.memory_mib = 512;
    run.processes = 64;
    run
}

/// OpenCode's check before a new image goes live (`openCodeQualification`): it must report the recipe's version.
pub async fn qualify(runtime: &AgentRuntime, image: &str) -> Vec<String> {
    let process = match runtime.start(&version_run(image)).await {
        Ok(process) => process,
        Err(failure) => return vec![format!("OpenCode did not start: {}", failure.message())],
    };
    process.close_input().await;
    drop(process.stderr());
    let version = match process.stdout() {
        Some(out) => super::lines::all(out, 4096).await,
        None => Vec::new(),
    };
    if process.wait_for(Duration::from_secs(60)).await.is_none() {
        process.destroy().await;
    }
    if String::from_utf8_lossy(&version).contains(VERSION) {
        Vec::new()
    } else {
        vec!["OpenCode reported another version".to_owned()]
    }
}

/// OpenCode's image plan (`AgentImages.openCodePlan`): from the release archive the owner placed at
/// `WORDPERCH_OPENCODE_ARCHIVE`, with the C library from `WORDPERCH_OPENCODE_GLIBC` (else Claude's) and the trust
/// store at `WORDPERCH_OPENCODE_TRUST_STORE`. Nothing is downloaded. `None` only if the recipe can't be built.
pub fn plan(runtime: &AgentRuntime, env: &Env) -> Option<HarnessPlan> {
    let recipe = wordperch_agents::recipes::open_code().recipe?.image_recipe().ok()?;
    let setting = |name: &str| env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let Some(archive) = setting("WORDPERCH_OPENCODE_ARCHIVE") else {
        return Some(HarnessPlan::waiting(recipe, OPENCODE_WAITING));
    };
    let Some(glibc) = setting("WORDPERCH_OPENCODE_GLIBC").or_else(|| setting("WORDPERCH_CLAUDE_GLIBC")) else {
        return Some(HarnessPlan::waiting(
            recipe,
            "Set WORDPERCH_OPENCODE_GLIBC to the C library OpenCode links",
        ));
    };
    let trust =
        setting("WORDPERCH_OPENCODE_TRUST_STORE").unwrap_or_else(|| "/etc/ssl/certs/ca-certificates.crt".into());
    let (glibc, trust) = (PathBuf::from(glibc), PathBuf::from(trust));
    let checker = runtime.clone();
    Some(HarnessPlan {
        recipe,
        source: ProgramSource::Local(PathBuf::from(archive)),
        layout: Arc::new(move |archive| layout(&glibc, &trust, unpack(archive)?)),
        smoke: Arc::new(move |image| {
            let runtime = checker.clone();
            Box::pin(async move { qualify(&runtime, &image).await })
        }),
        unmanaged: false,
    })
}

/// Builds the relay's image from its static build and `trust_store`, `FROM scratch`. Nothing is pulled.
pub async fn build_relay_image(
    runtime: &AgentRuntime,
    bytes: Vec<u8>,
    trust_store: &Path,
) -> Result<String, wordperch_agents::Error> {
    let digest = wordperch_agents::sha256(&bytes);
    let trust = tokio::fs::read(trust_store)
        .await
        .map_err(|e| wordperch_agents::Error::refused(format!("The trust store can't be read: {e}")))?;
    let files = [
        TarEntry::new("etc", None, 0x1ed)?,
        TarEntry::new("etc/ssl", None, 0x1ed)?,
        TarEntry::new("etc/ssl/certs", None, 0x1ed)?,
        TarEntry::new("relay", Some(bytes), 0x1ed)?,
        TarEntry::new("etc/ssl/certs/ca-certificates.crt", Some(trust), 0x1a4)?,
    ];
    let tag = format!("localhost/wordperch-relay:{}", &digest[..16]);
    let labels = BTreeMap::from([(relay::LABEL.to_owned(), digest)]);
    runtime
        .build_image(
            &tag,
            &files,
            AGENT_USER,
            &[relay::BINARY.to_owned()],
            &labels,
            "scratch",
        )
        .await
}

/// The key relay's image, built once from the relay that ships with the server (`AgentHost.relay`).
pub fn bundled_relay(runtime: Option<AgentRuntime>, trust_store: PathBuf) -> ImageFn {
    let Some(runtime) = runtime else {
        return Arc::new(|| {
            Box::pin(async { Err(wordperch_agents::Error::refused(wordperch_agents::host::NO_ENGINE)) })
        });
    };
    lazy_image(move || {
        let (runtime, trust) = (runtime.clone(), trust_store.clone());
        async move {
            let bytes = wordperch_agents::helpers::bundled(&runtime, "relay", "key relay").await?;
            build_relay_image(&runtime, bytes, &trust).await
        }
    })
}

// ---------------------------------------------------------------------------------------------------------------
// One task's containers.

/// OpenCode's containers on the runtime, for one provider's internal network (`OpenCodeContainers`).
#[derive(Clone)]
pub struct OpenCodeContainers {
    runtime: AgentRuntime,
    image: String,
    relay_image: String,
    proxy: String,
    provider: String,
}

impl std::fmt::Debug for OpenCodeContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenCodeContainers")
    }
}

fn image_id(id: &str) -> bool {
    id.strip_prefix("sha256:")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// Containers that must not outlive the task: removed when it ends, however it ends.
#[derive(Default)]
struct Cleanup(Mutex<Vec<Arc<ContainerProcess>>>);

impl Cleanup {
    fn keep(&self, process: ContainerProcess) -> Arc<ContainerProcess> {
        let process = Arc::new(process);
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&process));
        process
    }

    async fn now(&self) {
        let all: Vec<_> = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        for process in all.iter().rev() {
            process.destroy().await;
        }
    }
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let all: Vec<_> = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        if all.is_empty() {
            return;
        }
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                for process in all.iter().rev() {
                    process.destroy().await;
                }
            });
        }
    }
}

/// The relay's log as it arrives.
#[derive(Default)]
struct Log {
    lines: Mutex<Vec<RelayLine>>,
    ended: AtomicBool,
    wake: Notify,
}

impl Log {
    fn lines(&self) -> Vec<RelayLine> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The relay's output reached its end.
    fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    fn any(&self, test: impl Fn(&RelayLine) -> bool) -> bool {
        self.lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(test)
    }

    /// OpenRouter refused a completion for its rate limit.
    fn busy(&self) -> bool {
        self.any(|l| l.completion() && l.status() == Some(429))
    }

    /// Waits up to `limit` for `test`, or for the log to end.
    async fn wait(&self, limit: Duration, test: impl Fn(&Self) -> bool) {
        let until = Instant::now() + limit;
        while !test(self) && !self.ended.load(Ordering::SeqCst) && Instant::now() < until {
            let _ = tokio::time::timeout(Duration::from_millis(50), self.wake.notified()).await;
        }
    }
}

fn read_log(process: &ContainerProcess, log: Arc<Log>) {
    drop(process.stderr());
    let Some(out) = process.stdout() else {
        log.ended.store(true, Ordering::SeqCst);
        return;
    };
    tokio::spawn(async move {
        let mut lines = Lines::new(out);
        while let Ok(Some(line)) = lines.next().await {
            if let Some(parsed) = RelayLine::parse(&line) {
                log.lines.lock().unwrap_or_else(PoisonError::into_inner).push(parsed);
                log.wake.notify_waiters();
            }
        }
        log.ended.store(true, Ordering::SeqCst);
        log.wake.notify_waiters();
    });
}

impl OpenCodeContainers {
    /// `image` runs OpenCode, `relay_image` the key relay; `proxy` is the provider's egress proxy, the relay's only
    /// way out.
    pub fn new(runtime: AgentRuntime, image: &str, relay_image: &str, proxy: &str) -> Result<Self, OpenCodeFailure> {
        if !image_id(image) || !image_id(relay_image) {
            return Err(OpenCodeFailure::new(OpenCodeProblem::Sandbox, "Failed requirement."));
        }
        Ok(Self {
            runtime,
            image: image.to_owned(),
            relay_image: relay_image.to_owned(),
            proxy: proxy.to_owned(),
            provider: PROVIDER.to_owned(),
        })
    }

    async fn internal(&self) -> Result<String, OpenCodeFailure> {
        self.runtime
            .internal_network(&self.provider)
            .await
            .map_err(|e| sandbox(&e))
    }

    /// The relay's container: the one model, the server's fields, and the key on standard input.
    pub async fn relay_run(&self, model: &str, body: &Value) -> Result<Run, OpenCodeFailure> {
        let port = format!(":{}", relay::PORT);
        let body = body.to_string();
        let args = ["-listen", &port, "-key", "-", "-model", model, "-body", &body];
        let mut run = Run::new(Role::Agent, &self.relay_image, &args, &self.provider);
        run.entrypoint = Some(vec![relay::BINARY.to_owned()]);
        run.network = Network::internal(&self.internal().await?, &self.proxy, Vec::new())
            .map_err(|r| OpenCodeFailure::new(OpenCodeProblem::Sandbox, r.0))?;
        run.memory_mib = 64;
        run.processes = 64;
        Ok(run)
    }

    /// OpenCode's container, whose only proxy is the relay at `relay`.
    pub async fn agent_run(&self, model: &str, relay: &str) -> Result<Run, OpenCodeFailure> {
        let mut run = Run::new(Role::Agent, &self.image, &["acp"], &self.provider);
        run.entrypoint = Some(vec![BINARY.to_owned()]);
        run.environment = environment(model, &format!("{relay}/api/v1"))
            .map_err(|why| OpenCodeFailure::new(OpenCodeProblem::Sandbox, why))?;
        run.network = Network::internal(&self.internal().await?, relay, Vec::new())
            .map_err(|r| OpenCodeFailure::new(OpenCodeProblem::Sandbox, r.0))?;
        Ok(run)
    }

    /// Starts the relay with `key` and waits until it listens; the relay and its internal address.
    async fn start_relay(
        &self,
        key: &Secret,
        model: &str,
        body: &Value,
        cleanup: &Cleanup,
        log: &Arc<Log>,
    ) -> Result<(Arc<ContainerProcess>, String), OpenCodeFailure> {
        let run = self.relay_run(model, body).await?;
        let started = cleanup.keep(self.runtime.start(&run).await.map_err(|e| sandbox(&e))?);
        read_log(&started, Arc::clone(log));
        let bearer = zeroize::Zeroizing::new(json!({"bearer": key.reveal()}).to_string());
        let _ = started.write(bearer.as_bytes()).await;
        started.close_input().await;
        log.wait(Duration::from_secs(30), |l| {
            l.any(|x| x.event().as_deref() == Some("start"))
        })
        .await;
        if !log.any(|x| x.event().as_deref() == Some("start")) {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Relay,
                "The key relay did not start",
            ));
        }
        let network = self.internal().await?;
        let addresses = self
            .runtime
            .addresses(&started.container)
            .await
            .map_err(|e| sandbox(&e))?;
        let address = addresses
            .get(&network)
            .filter(|a| ipv4(a))
            .cloned()
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Relay, "The key relay has no internal address"))?;
        Ok((started, address))
    }

    /// Runs one prompt: starts the relay with `key`, then OpenCode, opens a session pinned to `model` and sends
    /// `prompt`. Both containers are removed afterwards, and if the task is dropped.
    pub async fn run(
        &self,
        key: &Secret,
        model: &str,
        body: &Value,
        prompt: &str,
        seconds: u64,
    ) -> Result<OpenCodeOutcome, OpenCodeFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(|e| sandbox(&e))?;
        if labels.get(PROGRAM_LABEL).map(String::as_str) != Some(PROGRAM) {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Sandbox,
                "The image is not an OpenCode recipe image",
            ));
        }
        let cleanup = Cleanup::default();
        let log = Arc::new(Log::default());
        let (key_relay, address) = self.start_relay(key, model, body, &cleanup, &log).await?;
        let run = self
            .agent_run(model, &format!("http://{address}:{}", relay::PORT))
            .await?;
        let agent = cleanup.keep(self.runtime.start(&run).await.map_err(|e| sandbox(&e))?);
        let busy = {
            let log = Arc::clone(&log);
            move || log.busy()
        };
        let asked = Acp::open(Arc::clone(&agent))
            .ask(&session_model(model), prompt, seconds, &busy)
            .await;
        // The relay writes a completion's line just after OpenCode has its response: only its whole log counts.
        let drained = drain(&agent, &key_relay, &log).await;
        cleanup.now().await;
        let (problem, detail) = match asked {
            Ok(text) if drained => {
                return Ok(OpenCodeOutcome {
                    text,
                    relay: log.lines(),
                });
            }
            Ok(_) => (OpenCodeProblem::Failed, relay::UNDRAINED.to_owned()),
            // Only a whole log shows that OpenRouter refused every completion.
            Err(_) if log.busy() && !drained => (OpenCodeProblem::Failed, relay::UNDRAINED.to_owned()),
            Err(_) if log.busy() => (
                OpenCodeProblem::Busy,
                "OpenRouter is rate limiting the model".to_owned(),
            ),
            Err(failure) => (failure.problem, failure.detail),
        };
        Err(OpenCodeFailure {
            problem,
            detail,
            relay: log.lines(),
        })
    }
}

/// Stops the relay once OpenCode is gone (#270): it takes no new request, lets each one in flight finish and write its
/// line, and ends its log with [`relay::DRAINED`]. True only when that line came and the log ended within the bounds;
/// a relay that hangs is killed after [`relay::GRACE`].
async fn drain(agent: &ContainerProcess, key_relay: &ContainerProcess, log: &Log) -> bool {
    agent.destroy().await;
    key_relay.stop(relay::GRACE).await;
    log.wait(LOG_END, |_| false).await;
    log.ended() && log.any(|l| l.event().as_deref() == Some(relay::DRAINED))
}

// ---------------------------------------------------------------------------------------------------------------
// ACP.

const MAX_OUTPUT: usize = 4 << 20;

#[derive(Default)]
struct AcpState {
    replies: HashMap<i64, Map<String, Value>>,
    updates: Vec<Map<String, Value>>,
    next: i64,
    ended: bool,
    refused: Option<OpenCodeFailure>,
    pinned: Option<String>,
    session: Option<String>,
}

/// A minimal ACP client for one OpenCode session (JSON-RPC 2.0, one message per line). It refuses every request
/// the agent makes of it. Any tool call, a model switch or a session on another model stops the task.
struct Acp {
    process: Arc<ContainerProcess>,
    state: Arc<Mutex<AcpState>>,
    wake: Arc<Notify>,
}

fn text(o: &Map<String, Value>, name: &str) -> Option<String> {
    o.get(name).and_then(Value::as_str).map(str::to_owned)
}

/// The session's model setting (`Acp.modelOption`).
fn model_option(options: Option<&Value>) -> Option<Map<String, Value>> {
    options?
        .as_array()?
        .iter()
        .filter_map(Value::as_object)
        .find(|o| text(o, "category").as_deref() == Some("model") || text(o, "id").as_deref() == Some("model"))
        .cloned()
}

/// Every value the setting offers, grouped or not (`Acp.values`).
fn values(option: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for entry in option.get("options").and_then(Value::as_array).into_iter().flatten() {
        let Some(item) = entry.as_object() else { continue };
        if let Some(value) = text(item, "value") {
            out.push(value);
        } else {
            let group = item.get("options").and_then(Value::as_array).into_iter().flatten();
            out.extend(group.filter_map(Value::as_object).filter_map(|o| text(o, "value")));
        }
    }
    out
}

/// A message's id as `longOrNull` reads it.
fn long(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn lock(state: &Mutex<AcpState>) -> std::sync::MutexGuard<'_, AcpState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn refuse(state: &Mutex<AcpState>, failure: OpenCodeFailure) {
    let mut state = lock(state);
    if state.refused.is_none() {
        state.refused = Some(failure);
    }
}

impl Acp {
    fn open(process: Arc<ContainerProcess>) -> Self {
        let acp = Self {
            process,
            state: Arc::default(),
            wake: Arc::new(Notify::new()),
        };
        drop(acp.process.stderr());
        let (process, state, wake) = (Arc::clone(&acp.process), Arc::clone(&acp.state), Arc::clone(&acp.wake));
        tokio::spawn(async move {
            if let Some(out) = process.stdout() {
                let mut lines = Lines::bounded(out, MAX_OUTPUT);
                let mut size = 0usize;
                loop {
                    let line = match lines.next().await {
                        Ok(Some(line)) => line,
                        Err(super::lines::Stop::TooLong) => {
                            refuse(
                                &state,
                                OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode wrote too much"),
                            );
                            break;
                        }
                        _ => break,
                    };
                    size += line.encode_utf16().count();
                    if size > MAX_OUTPUT {
                        refuse(
                            &state,
                            OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode wrote too much"),
                        );
                        break;
                    }
                    if let Ok(Value::Object(message)) = serde_json::from_str::<Value>(&line) {
                        handle(&process, &state, message).await;
                    }
                    wake.notify_waiters();
                }
            }
            lock(&state).ended = true;
            wake.notify_waiters();
        });
        acp
    }

    async fn request(
        &self,
        method: &str,
        params: Value,
        until: Instant,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Map<String, Value>, OpenCodeFailure> {
        let id = {
            let mut state = lock(&self.state);
            state.next += 1;
            state.next - 1
        };
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let _ = self.process.write(format!("{message}\n").as_bytes()).await;
        loop {
            {
                let mut state = lock(&self.state);
                if let Some(refused) = &state.refused {
                    return Err(refused.clone());
                }
                if let Some(reply) = state.replies.remove(&id) {
                    if reply.get("error").is_some_and(Value::is_object) {
                        return Err(OpenCodeFailure::new(
                            OpenCodeProblem::Failed,
                            format!("OpenCode refused {method}"),
                        ));
                    }
                    return Ok(reply
                        .get("result")
                        .and_then(Value::as_object)
                        .cloned()
                        .unwrap_or_default());
                }
                if state.ended {
                    return Err(OpenCodeFailure::new(
                        OpenCodeProblem::Failed,
                        format!("OpenCode ended during {method}"),
                    ));
                }
            }
            if stop() {
                self.cancel().await;
                return Err(OpenCodeFailure::new(
                    OpenCodeProblem::Cancelled,
                    "the task was cancelled",
                ));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(OpenCodeFailure::new(
                    OpenCodeProblem::Timeout,
                    "OpenCode did not answer in time",
                ));
            }
            let _ = tokio::time::timeout(left.min(Duration::from_millis(200)), self.wake.notified()).await;
        }
    }

    async fn cancel(&self) {
        let session = lock(&self.state).session.clone();
        if let Some(session) = session {
            let message = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}});
            let _ = self.process.write(format!("{message}\n").as_bytes()).await;
        }
    }

    /// Opens a session that must be on `model` alone, sends `prompt` and returns the agent's reply.
    async fn ask(
        &self,
        model: &str,
        prompt: &str,
        seconds: u64,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<String, OpenCodeFailure> {
        lock(&self.state).pinned = Some(model.to_owned());
        let until = Instant::now() + Duration::from_secs(seconds);
        let initialize = json!({
            "protocolVersion": 1,
            "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
            "clientInfo": {"name": "wordperch", "version": "1"},
        });
        self.request("initialize", initialize, until, stop).await?;
        let opened = self
            .request("session/new", json!({"cwd": "/work", "mcpServers": []}), until, stop)
            .await?;
        let id = text(&opened, "sessionId")
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Failed, "OpenCode opened no session"))?;
        lock(&self.state).session = Some(id.clone());
        // #160: the session must be on the pinned model and offer no other. Checked before anything is sent.
        let option = model_option(opened.get("configOptions"))
            .ok_or_else(|| OpenCodeFailure::new(OpenCodeProblem::Model, "the session has no model setting"))?;
        if text(&option, "currentValue").as_deref() != Some(model) || values(&option) != [model] {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Model,
                "the session is not on the one pinned model",
            ));
        }
        let start = lock(&self.state).updates.len();
        let params = json!({"sessionId": id, "prompt": [{"type": "text", "text": prompt}]});
        let result = self.request("session/prompt", params, until, stop).await?;
        let state = lock(&self.state);
        if let Some(refused) = &state.refused {
            return Err(refused.clone());
        }
        if text(&result, "stopReason").as_deref() != Some("end_turn") {
            return Err(OpenCodeFailure::new(
                OpenCodeProblem::Failed,
                "the turn did not end normally",
            ));
        }
        Ok(state.updates[start.min(state.updates.len())..]
            .iter()
            .filter(|u| text(u, "sessionUpdate").as_deref() == Some("agent_message_chunk"))
            .filter_map(|u| u.get("content").and_then(Value::as_object))
            .filter(|c| text(c, "type").as_deref() == Some("text"))
            .filter_map(|c| text(c, "text"))
            .collect())
    }
}

/// One message from OpenCode: a request of the client (always refused), an update, or a reply.
async fn handle(process: &ContainerProcess, state: &Mutex<AcpState>, message: Map<String, Value>) {
    let method = text(&message, "method");
    if let (Some(method), Some(id)) = (&method, message.get("id")) {
        let reply = if method == "session/request_permission" {
            let options = message
                .get("params")
                .and_then(|p| p.get("options"))
                .and_then(Value::as_array);
            let reject = options
                .into_iter()
                .flatten()
                .filter_map(Value::as_object)
                .find(|o| text(o, "kind").is_some_and(|k| k.starts_with("reject")))
                .and_then(|o| text(o, "optionId"));
            let outcome = match reject {
                Some(option) => json!({"outcome": "selected", "optionId": option}),
                None => json!({"outcome": "cancelled"}),
            };
            json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "refused by WordPerch"}})
        };
        let _ = process.write(format!("{reply}\n").as_bytes()).await;
        refuse(
            state,
            OpenCodeFailure::new(OpenCodeProblem::Tool, "OpenCode asked for a tool or a file"),
        );
        return;
    }
    if method.as_deref() == Some("session/update") {
        let Some(update) = message
            .get("params")
            .and_then(|p| p.get("update"))
            .and_then(Value::as_object)
            .cloned()
        else {
            return;
        };
        match text(&update, "sessionUpdate").as_deref() {
            // Without an allowlist, any tool call stops the task.
            Some("tool_call" | "tool_call_update") => {
                refuse(
                    state,
                    OpenCodeFailure::new(OpenCodeProblem::Tool, "OpenCode used a tool"),
                );
            }
            Some("config_option_update") => {
                let current = model_option(update.get("configOptions")).and_then(|o| text(&o, "currentValue"));
                if current.is_some() && current != lock(state).pinned {
                    refuse(
                        state,
                        OpenCodeFailure::new(OpenCodeProblem::Model, "OpenCode switched models"),
                    );
                }
            }
            _ => {}
        }
        lock(state).updates.push(update);
        return;
    }
    if let Some(id) = long(message.get("id")) {
        lock(state).replies.insert(id, message);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The provider.

/// The route for a reader and the model they picked for one answer, or why it can't run (Kotlin `ReaderRoute`).
pub type ReaderRoute =
    Arc<dyn Fn(String, Option<String>) -> BoxFuture<'static, Result<OpenRouter, Failure>> + Send + Sync>;

/// Readers' OpenRouter keys through OpenCode (`OpenCodeProvider.DECLARATION`).
pub fn declaration() -> Declaration {
    Declaration {
        cost: "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. \
               Turned off, a zero-retention endpoint answers from your own credits, within the limits you set. A key \
               without a credit limit is refused.",
        data_handling: "The passages go through OpenCode to OpenRouter and the one endpoint WordPerch names. Your key \
                        stays in your vault on this server and never enters OpenCode.",
        via: Some("OpenCode"),
        ..router::declaration()
    }
}

/// Readers' OpenRouter keys, run only through OpenCode (Kotlin `OpenCodeProvider`, #157). `router` holds the
/// reader's key and does everything but send; OpenCode writes the one completion itself, through the key relay.
/// Afterwards the relay's log must show exactly one completion, and OpenRouter's own record of it must match.
#[derive(Clone)]
pub struct OpenCodeProvider {
    router: OpenRouter,
    hosting: Hosting,
    relay: ImageFn,
    for_reader: ReaderRoute,
    seconds: u64,
    declaration: Arc<Declaration>,
}

impl std::fmt::Debug for OpenCodeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenCodeProvider")
    }
}

/// The receipt the relay saw for the one completion.
struct Receipt {
    id: String,
    input: i64,
    output: i64,
    cost: Decimal,
}

impl OpenCodeProvider {
    /// `relay` is the key relay's image ([`bundled_relay`]). Without `for_reader`, every reader runs on `router`.
    pub fn new(router: OpenRouter, hosting: Hosting, relay: ImageFn, for_reader: Option<ReaderRoute>) -> Self {
        let fixed = router.clone();
        let for_reader = for_reader.unwrap_or_else(|| {
            Arc::new(move |_, _| {
                let route = fixed.clone();
                Box::pin(async move { Ok(route) })
            })
        });
        Self {
            router,
            hosting,
            relay,
            for_reader,
            seconds: SECONDS,
            declaration: Arc::new(declaration()),
        }
    }

    /// How long one task may take; tests only.
    #[must_use]
    pub fn seconds(mut self, seconds: u64) -> Self {
        self.seconds = seconds;
        self
    }

    /// The containers for one task, from the image verified just now (`AgentHost.openCodeContainers`).
    async fn containers(&self) -> Result<OpenCodeContainers, Failure> {
        let built = async {
            let runtime = self
                .hosting
                .runtime()
                .map_err(|_| {
                    wordperch_agents::Error::refused(wordperch_agents::host::NO_ENGINE.replace("Claude", "OpenCode"))
                })?
                .clone();
            let image = self.hosting.verified(PROGRAM).await?.image;
            let relay = (self.relay)().await?;
            let proxy = self.hosting.proxy(PROVIDER).await?;
            Ok::<_, wordperch_agents::Error>((runtime, image, relay, proxy))
        };
        match built.await {
            Ok((runtime, image, relay, proxy)) => OpenCodeContainers::new(runtime, &image, &relay, &proxy)
                .map_err(|f| Failure::with(Problem::Unavailable, f.detail)),
            Err(failure) => {
                let reason = match failure.message() {
                    "" => "The container engine did not answer".to_owned(),
                    message => message.to_owned(),
                };
                self.hosting.runs.refused(PROGRAM, "other", &reason);
                Err(Failure::with(Problem::Unavailable, failure.message()))
            }
        }
    }

    async fn attempt(&self, request: TaskRequest) -> Result<TaskResult, Failure> {
        // Every check before sending; a failure here means nothing was sent.
        let route = (self.for_reader)(request.reader.clone(), request.model.clone()).await?;
        let prepared = route.prepare(&request).await?;
        if prepared.free_only && prepared.ceiling.signum() != 0 {
            return Err(Failure::with(Problem::Unavailable, "only free models run here"));
        }
        let containers = self.containers().await?;
        let mut ledger = Ledger::new(&self.hosting, prepared.format.name);
        let ran = containers
            .run(
                &prepared.key,
                &prepared.model,
                &prepared.pinned(),
                &prepared.prompt(),
                self.seconds,
            )
            .await;
        let outcome = match ran {
            Ok(outcome) => outcome,
            Err(failure) => {
                if failure.problem == OpenCodeProblem::Cancelled {
                    ledger.end("stopped", None);
                } else {
                    ledger.end("failed", Some(&failure.detail));
                }
                return Err(failed(&failure));
            }
        };
        self.settle(&route, &prepared, &request, &outcome, &mut ledger).await
    }

    async fn settle(
        &self,
        route: &OpenRouter,
        prepared: &Prepared,
        request: &TaskRequest,
        outcome: &OpenCodeOutcome,
        ledger: &mut Ledger<'_>,
    ) -> Result<TaskResult, Failure> {
        let receipt = match receipt(outcome) {
            Ok(receipt) => receipt,
            Err(failure) => {
                ledger.end("failed", Some(&failure.problem.wire().to_uppercase()));
                return Err(failure);
            }
        };
        (request.on_reference)(&receipt.id);
        let settled = async {
            let answer = Answer {
                id: receipt.id,
                content: outcome.text.clone(),
                input: receipt.input,
                output: receipt.output,
                cost: receipt.cost,
                reasoning: String::new(),
            };
            route.settle(prepared, &answer).await
        };
        match settled.await {
            Ok(result) => {
                ledger.end("completed", None);
                Ok(result)
            }
            Err(failure) => {
                ledger.end("failed", Some(&failure.problem.wire().to_uppercase()));
                Err(failure)
            }
        }
    }
}

/// The owner's record of one task's run; a task dropped before it ended is recorded as stopped.
struct Ledger<'a> {
    hosting: &'a Hosting,
    kind: &'static str,
    started: SystemTime,
    ended: bool,
}

impl<'a> Ledger<'a> {
    fn new(hosting: &'a Hosting, kind: &'static str) -> Self {
        Self {
            hosting,
            kind,
            started: SystemTime::now(),
            ended: false,
        }
    }

    fn end(&mut self, outcome: &str, reason: Option<&str>) {
        if !self.ended {
            self.ended = true;
            self.hosting
                .runs
                .ended(PROGRAM, self.kind, self.started, outcome, reason);
        }
    }
}

impl Drop for Ledger<'_> {
    fn drop(&mut self) {
        self.end("stopped", None);
    }
}

/// The one completion the relay forwarded, as it saw it. A refused request, a second completion or a missing usage
/// means the outcome can't be confirmed.
fn receipt(outcome: &OpenCodeOutcome) -> Result<Receipt, Failure> {
    let unknown = |why: String| Failure::with(Problem::OutcomeUnknown, why);
    let completions = outcome.completions();
    // OpenRouter's rate limit refused every completion: nothing ran, so nothing was charged.
    if !completions.is_empty() && completions.iter().all(|c| c.status() == Some(429)) {
        return Err(Failure::with(Problem::Quota, "OpenRouter is rate limiting the model"));
    }
    let denied = outcome.relay.iter().any(|l| {
        l.decision().as_deref() == Some("deny") && l.path().is_some_and(|p| relay::COMPLETIONS.contains(&p.as_str()))
    });
    if denied {
        return Err(Failure::with(
            Problem::Failed,
            "the key relay refused a completion from OpenCode",
        ));
    }
    let [completion] = completions.as_slice() else {
        return Err(unknown(format!(
            "OpenCode sent {} completions, not one",
            completions.len()
        )));
    };
    let id = completion
        .generation()
        .filter(|g| router::generation_shaped(g))
        .ok_or_else(|| unknown("the completion has no generation id".into()))?;
    if completion.status() != Some(200) || completion.outcome().as_deref() != Some("complete") {
        return Err(unknown(format!("{id}: the completion didn't finish")));
    }
    let usage = completion.usage().ok_or_else(|| unknown(format!("{id}: no usage")))?;
    let input = router::count(&usage, "prompt_tokens").ok_or_else(|| unknown(format!("{id}: no prompt tokens")))?;
    let output =
        router::count(&usage, "completion_tokens").ok_or_else(|| unknown(format!("{id}: no completion tokens")))?;
    let cost = router::decimal(&usage, "cost").ok_or_else(|| unknown(format!("{id}: no cost")))?;
    Ok(Receipt {
        id,
        input,
        output,
        cost,
    })
}

/// How a failure of OpenCode's containers reaches the reader.
fn failed(failure: &OpenCodeFailure) -> Failure {
    let problem = match failure.problem {
        OpenCodeProblem::Sandbox | OpenCodeProblem::Relay => Problem::Unavailable,
        // Every completion OpenRouter saw it refused for its rate limit; any other completion could have run.
        OpenCodeProblem::Busy => {
            if failure
                .relay
                .iter()
                .filter(|l| l.completion())
                .all(|l| l.status() == Some(429))
            {
                Problem::Quota
            } else {
                Problem::OutcomeUnknown
            }
        }
        // Something may have been sent before the stop: only OpenRouter's record can say.
        OpenCodeProblem::Timeout
        | OpenCodeProblem::Model
        | OpenCodeProblem::Tool
        | OpenCodeProblem::Failed
        | OpenCodeProblem::Cancelled => Problem::OutcomeUnknown,
    };
    Failure::with(problem, failure.detail.clone())
}

impl AccountProvider for OpenCodeProvider {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        self.router.status(reader)
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        self.router.begin_sign_in(reader)
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        self.router.disconnect(reader)
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(self.attempt(request))
    }

    fn usage<'a>(&'a self, reader: &'a str, reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        Box::pin(self.router.recorded(reader, reference))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use super::*;

    #[test]
    fn the_settings_deny_everything_but_the_pinned_model() {
        let settings = config("meta/muse:free", "http://10.89.0.2:8080/api/v1").unwrap();
        assert_eq!(settings["model"], "wordperch/meta/muse:free");
        assert_eq!(
            settings["permissions"],
            json!([{"action": "*", "resource": "*", "effect": "deny"}])
        );
        assert_eq!(settings["providers"]["wordperch"]["settings"]["apiKey"], PLACEHOLDER);
        assert_eq!(settings["policies"].as_array().unwrap().len(), 11);
        assert_eq!(config(" meta/muse", "http://10.89.0.2:8080/api/v1"), Err("model"));
        assert_eq!(
            config("meta/muse", "http://relay:8080/api/v1"),
            Err("the relay is reached only at its internal address")
        );
        let env = environment("meta/muse", "http://10.89.0.2:8080/api/v1").unwrap();
        assert_eq!(env.len(), 17);
        assert!(!env.values().any(|v| v.contains("sk-or-")));
    }

    #[test]
    fn the_archive_holds_one_program() {
        assert_eq!(
            unpack(b"not gzip").unwrap_err(),
            "The OpenCode archive is not a gzip'd tar"
        );
    }
}
