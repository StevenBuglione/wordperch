//! Codex's containers on the agent runtime (Kotlin `CodexContainers` and `CodexProcess`): the fixed process boundary,
//! and the volumes that each live for one step only.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use wordperch_agents::Error;
use wordperch_agents::host::ProxyFn;
use wordperch_agents::images::PROGRAM_LABEL;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_agents::tar::{self, TarEntry};

use super::{AUTH, BINARY, CodexFailure, CodexProblem, MAX_AUTH, MAX_MODELS, MODELS, PROVIDER, SCHEMA, stream};

fn pattern(text: &str) -> Regex {
    #[allow(clippy::expect_used, reason = "fixed patterns")]
    Regex::new(text).expect("pattern")
}

static IMAGE_ID: LazyLock<Regex> = LazyLock::new(|| pattern("^sha256:[0-9a-f]{64}$"));
static MODEL: LazyLock<Regex> = LazyLock::new(|| pattern("^[A-Za-z0-9][A-Za-z0-9._:-]{0,99}$"));

/// Inside the container. Nothing is inherited: no API key, endpoint or browser. The sandbox adds `HTTPS_PROXY`.
pub fn environment() -> BTreeMap<String, String> {
    [
        ("HOME", "/tmp"),
        ("CODEX_HOME", "/profile"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/var/empty"),
        ("LANG", "C.UTF-8"),
        ("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

/// Keeps the sign-in in `auth.json` inside the run's volume, never in a keyring the container doesn't have.
const STORE: [&str; 2] = ["-c", "cli_auth_credentials_store=\"file\""];

/// `codex login --device-auth`.
pub fn login_arguments() -> Vec<String> {
    ["login", "--device-auth"]
        .into_iter()
        .chain(STORE)
        .map(str::to_owned)
        .collect()
}

/// One structured answer and nothing else: no saved session, Codex's read-only sandbox, user config and rules
/// ignored, web search and the shell tool off, the answer held to a fixed schema. The prompt arrives on standard
/// input (`-`), never on the command line.
pub fn explain_arguments(model: Option<&str>) -> Result<Vec<String>, CodexFailure> {
    let mut arguments: Vec<&str> = vec![
        "exec",
        "--json",
        "--ephemeral",
        "--skip-git-repo-check",
        "--sandbox",
        "read-only",
        "--ignore-user-config",
        "--ignore-rules",
        "--output-schema",
        SCHEMA,
        "-C",
        "/work",
    ];
    arguments.extend(STORE);
    arguments.extend(["-c", "web_search=\"disabled\"", "-c", "features.shell_tool=false"]);
    if let Some(model) = model {
        if !MODEL.is_match(model) {
            return Err(CodexFailure::new(CodexProblem::Sandbox, "model id"));
        }
        arguments.extend(["-m", model]);
    }
    arguments.push("-");
    Ok(arguments.into_iter().map(str::to_owned).collect())
}

/// What Explain sends on standard input.
pub fn prompt(passage: &str) -> String {
    format!("{}\n\nExcerpt:\n{passage}", stream::INSTRUCTIONS)
}

/// The answer schema, as Kotlin's `buildJsonObject` prints it.
pub fn schema() -> String {
    serde_json::json!({
        "type": "object",
        "properties": {"meaning": {"type": "string"}, "evidence": {"type": "string"}},
        "required": ["meaning", "evidence"],
        "additionalProperties": false,
    })
    .to_string()
}

#[allow(clippy::needless_pass_by_value, reason = "passed to map_err")]
fn sandboxed(failure: Error) -> CodexFailure {
    CodexFailure::new(CodexProblem::Sandbox, failure.message())
}

/// Codex's containers on the runtime. `image` runs Codex; `prepare_image` holds `/bin/sh` and `/bin/tar` for the
/// fixed volume steps. Every reader volume here lives for one step only.
#[derive(Clone)]
pub struct CodexContainers {
    runtime: AgentRuntime,
    pub image: String,
    prepare_image: String,
    proxy: ProxyFn,
}

impl std::fmt::Debug for CodexContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CodexContainers")
    }
}

impl CodexContainers {
    pub fn new(runtime: AgentRuntime, image: &str, prepare_image: &str, proxy: ProxyFn) -> Result<Self, CodexFailure> {
        if !IMAGE_ID.is_match(image) || !IMAGE_ID.is_match(prepare_image) {
            return Err(CodexFailure::new(CodexProblem::Sandbox, "Failed requirement."));
        }
        Ok(Self {
            runtime,
            image: image.to_owned(),
            prepare_image: prepare_image.to_owned(),
            proxy,
        })
    }

    pub fn runtime(&self) -> &AgentRuntime {
        &self.runtime
    }

    async fn clear(&self, reader: &str) -> Result<(), Error> {
        if self.runtime.has_volume(PROVIDER, reader).await? {
            self.runtime.remove_volume(PROVIDER, reader).await?;
        }
        Ok(())
    }

    /// A new, empty volume for `reader`, after removing any a stopped server left behind.
    pub async fn fresh_volume(&self, reader: &str) -> Result<String, CodexFailure> {
        self.clear(reader).await.map_err(sandboxed)?;
        self.runtime
            .volume(PROVIDER, reader, &self.prepare_image)
            .await
            .map_err(sandboxed)
    }

    /// A new volume holding `auth` as `auth.json` (`0600`), unpacked inside the sandbox by the agent's own user.
    pub async fn volume_with(&self, reader: &str, auth: &[u8]) -> Result<String, CodexFailure> {
        self.clear(reader).await.map_err(sandboxed)?;
        let entry = TarEntry::new(AUTH, Some(auth.to_vec()), 0x180)
            .map_err(|e| CodexFailure::new(CodexProblem::Sandbox, e.0))?;
        let archive = zeroize::Zeroizing::new(tar::write(&[entry]));
        self.runtime
            .import_volume(PROVIDER, reader, &self.prepare_image, &archive)
            .await
            .map_err(sandboxed)
    }

    /// Codex's `auth.json` in `reader`'s volume, or `None`. Read without running anything.
    pub async fn read_auth(&self, reader: &str) -> Result<Option<Vec<u8>>, CodexFailure> {
        self.runtime
            .read_file(PROVIDER, reader, &self.image, AUTH, MAX_AUTH)
            .await
            .map_err(sandboxed)
    }

    /// The models Codex listed for this reader's plan, from the `models_cache.json` it keeps beside the sign-in
    /// after it asks `OpenAI`, or `None`. Read without running anything; it holds no token or account.
    pub async fn read_models(&self, reader: &str) -> Result<Option<Vec<u8>>, CodexFailure> {
        self.runtime
            .read_file(PROVIDER, reader, &self.image, MODELS, MAX_MODELS)
            .await
            .map_err(sandboxed)
    }

    pub async fn remove_volume(&self, reader: &str) -> Result<(), CodexFailure> {
        self.clear(reader).await.map_err(sandboxed)
    }

    /// The exact container one step uses. Nothing here comes from a reader or the model.
    pub async fn sandbox_run(&self, volume: &str, arguments: &[String]) -> Result<Run, CodexFailure> {
        let network = self.runtime.internal_network(PROVIDER).await.map_err(sandboxed)?;
        let proxy = (self.proxy)(PROVIDER.to_owned()).await.map_err(sandboxed)?;
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let mut run = Run::new(Role::Agent, &self.image, &arguments, PROVIDER);
        run.entrypoint = Some(vec![BINARY.to_owned()]);
        run.environment = environment();
        run.volume = Some(volume.to_owned());
        run.network = Network::internal(&network, &proxy, Vec::new())
            .map_err(|e| CodexFailure::new(CodexProblem::Sandbox, e.0))?;
        run.memory_mib = 1024;
        run.processes = 256;
        Ok(run)
    }

    /// Starts one step, from an image that must be Codex's recipe image.
    pub async fn start(&self, volume: &str, arguments: &[String]) -> Result<ContainerProcess, CodexFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(sandboxed)?;
        if labels.get(PROGRAM_LABEL).map(String::as_str) != Some(PROVIDER) {
            return Err(CodexFailure::new(
                CodexProblem::Sandbox,
                "The image is not a Codex recipe image",
            ));
        }
        let run = self.sandbox_run(volume, arguments).await?;
        self.runtime.start(&run).await.map_err(sandboxed)
    }
}
