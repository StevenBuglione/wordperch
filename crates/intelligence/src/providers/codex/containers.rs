use std::collections::BTreeMap;
use std::sync::LazyLock;

use wordperch_agents::Error;
use wordperch_agents::host::ProxyFn;
use wordperch_agents::images::PROGRAM_LABEL;
use wordperch_agents::process::ContainerProcess;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::sandbox::{Network, Role, Run};
use wordperch_agents::tar::{self, TarEntry};

use super::{AUTH, BINARY, CodexFailure, CodexProblem, MAX_AUTH, MAX_MODELS, MODELS, PROVIDER, SCHEMA, stream};
use crate::providers::pattern::Pattern;

fn pattern(text: &str) -> Pattern {
    Pattern::new(text)
}

static IMAGE_ID: LazyLock<Pattern> = LazyLock::new(|| pattern("^sha256:[0-9a-f]{64}$"));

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

const STORE: [&str; 2] = ["-c", "cli_auth_credentials_store=\"file\""];

pub fn login_arguments() -> Vec<String> {
    ["login", "--device-auth"]
        .into_iter()
        .chain(STORE)
        .map(str::to_owned)
        .collect()
}

pub fn prompt(passage: &str) -> String {
    format!("{}\n\nExcerpt:\n{passage}", stream::INSTRUCTIONS)
}

pub fn schema() -> String {
    serde_json::json!({
        "type": "object",
        "properties": {"meaning": {"type": "string"}, "evidence": {"type": "string"}},
        "required": ["meaning", "evidence"],
        "additionalProperties": false,
    })
    .to_string()
}

impl From<Error> for CodexFailure {
    fn from(failure: Error) -> Self {
        Self::new(CodexProblem::Sandbox, failure.message())
    }
}

#[derive(Clone)]
pub struct CodexContainers {
    runtime: AgentRuntime,
    pub image: String,
    pub version: String,
    prepare_image: String,
    proxy: ProxyFn,
    direct: Vec<String>,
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
            version: String::new(),
            prepare_image: prepare_image.to_owned(),
            proxy,
            direct: Vec::new(),
        })
    }

    #[must_use]
    pub fn reaching(mut self, address: &str) -> Self {
        self.direct = vec![address.to_owned()];
        self
    }

    #[must_use]
    pub fn of_version(mut self, version: String) -> Self {
        self.version = version;
        self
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

    pub async fn fresh_volume(&self, reader: &str) -> Result<String, CodexFailure> {
        self.clear(reader).await.map_err(CodexFailure::from)?;
        self.runtime
            .volume(PROVIDER, reader, &self.prepare_image)
            .await
            .map_err(CodexFailure::from)
    }

    pub async fn volume_with(&self, reader: &str, auth: &[u8], schema: Option<&str>) -> Result<String, CodexFailure> {
        self.clear(reader).await.map_err(CodexFailure::from)?;
        let files = std::iter::once((AUTH, auth)).chain(schema.map(|schema| (SCHEMA, schema.as_bytes())));
        let entries: Vec<TarEntry> = files
            .map(|(name, bytes)| TarEntry::new(name, Some(bytes.to_vec()), 0x180))
            .collect::<Result<_, _>>()
            .map_err(|e| CodexFailure::new(CodexProblem::Sandbox, e.0))?;
        let archive = zeroize::Zeroizing::new(tar::write(&entries));
        self.runtime
            .import_volume(PROVIDER, reader, &self.prepare_image, &archive)
            .await
            .map_err(CodexFailure::from)
    }

    pub async fn read_auth(&self, reader: &str) -> Result<Option<Vec<u8>>, CodexFailure> {
        self.runtime
            .read_file(PROVIDER, reader, &self.image, AUTH, MAX_AUTH)
            .await
            .map_err(CodexFailure::from)
    }

    pub async fn read_models(&self, reader: &str) -> Result<Option<Vec<u8>>, CodexFailure> {
        self.runtime
            .read_file(PROVIDER, reader, &self.image, MODELS, MAX_MODELS)
            .await
            .map_err(CodexFailure::from)
    }

    pub async fn remove_volume(&self, reader: &str) -> Result<(), CodexFailure> {
        self.clear(reader).await.map_err(CodexFailure::from)
    }

    pub async fn sandbox_run(&self, volume: &str, arguments: &[String]) -> Result<Run, CodexFailure> {
        let network = self
            .runtime
            .internal_network(PROVIDER)
            .await
            .map_err(CodexFailure::from)?;
        let proxy = (self.proxy)(PROVIDER.to_owned()).await.map_err(CodexFailure::from)?;
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let mut run = Run::new(Role::Agent, &self.image, &arguments, PROVIDER);
        run.entrypoint = Some(vec![BINARY.to_owned()]);
        run.environment = environment();
        run.volume = Some(volume.to_owned());
        run.network = Network::internal(&network, &proxy, self.direct.clone())
            .map_err(|e| CodexFailure::new(CodexProblem::Sandbox, e.0))?;
        run.memory_mib = 1024;
        run.processes = 256;
        Ok(run)
    }

    pub async fn start(&self, volume: &str, arguments: &[String]) -> Result<ContainerProcess, CodexFailure> {
        let labels = self.runtime.labels(&self.image).await.map_err(CodexFailure::from)?;
        if labels.get(PROGRAM_LABEL).map(String::as_str) != Some(PROVIDER) {
            return Err(CodexFailure::new(
                CodexProblem::Sandbox,
                "The image is not a Codex recipe image",
            ));
        }
        let run = self.sandbox_run(volume, arguments).await?;
        self.runtime.start(&run).await.map_err(CodexFailure::from)
    }
}
