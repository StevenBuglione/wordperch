//! The language-neutral conformance suite and the Kotlin-versus-Rust differential runner, run over HTTP against any
//! server.
//!
//! `tests/integration/serve.py` prepares disposable servers with the synthetic fixture library and writes a
//! [`Descriptor`]. The suite then only speaks HTTP to them, and reads their database files only to compare two
//! servers' writes. See `docs/contributing/rust.md#conformance-and-comparison`.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod client;
pub mod compare;
pub mod contract;
pub mod database;
pub mod golden;
pub mod load;
pub mod receivers;
pub mod suite;

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Deserialize;

/// What `tests/integration/serve.py` started.
#[derive(Debug, Deserialize)]
pub struct Descriptor {
    pub servers: Vec<Server>,
    pub owner_cookie: String,
    pub reader_cookie: String,
    /// The reader's prepared book, with confirmed reading.
    pub book: String,
    /// The OpenID Connect stand-in every server signs in through (`serve.py --oidc`), if any.
    #[serde(default)]
    pub oidc: Option<Oidc>,
    /// The Kavita stand-in's accounts: `reader` (the prepared reader's) and `other` (not yet a reader).
    #[serde(default)]
    pub kavita_accounts: std::collections::BTreeMap<String, KavitaAccount>,
    /// `open` when the servers admit any Kavita account (`WORDPERCH_ALLOW_READER_ADMISSION=true`), `closed` when a
    /// new account needs an invitation.
    #[serde(default = "open")]
    pub reader_admission: String,
    /// An invitation for the Kavita account `lapsed` that expired an hour before the servers started.
    #[serde(default)]
    pub expired_invitation: Option<String>,
    /// The Kavita stand-in's address, as the prepared install's library has it.
    #[serde(default)]
    pub kavita: String,
    /// One more server of each kind on a fresh install: claimed, with no library yet.
    #[serde(default)]
    pub fresh: Option<Fresh>,
    /// The stand-ins for the services servers post to on their own (`tests/integration/receivers.py`).
    #[serde(default)]
    pub receivers: Option<Receivers>,
    /// The plugin fixtures, by name (`greeter-v1`, `view-lab`, ...): each one's Kotlin JAR and WebAssembly twin, where
    /// built (#269). A scenario installs the one its server runs ([`Server::kind`]), so both servers run the same
    /// behaviour (`tests/integration/serve.py`).
    #[serde(default)]
    pub plugin_fixtures: std::collections::BTreeMap<String, PluginFixture>,
}

/// One plugin fixture's two builds: the JAR Kotlin's host loads and the component the Rust host loads.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PluginFixture {
    pub jar: Option<PathBuf>,
    pub wasm: Option<PathBuf>,
}

/// Where the stand-in push services, relay, webhooks and Readwise listen, and how to drive them.
#[derive(Debug, Clone, Deserialize)]
pub struct Receivers {
    /// The control interface: recorded requests and the answers to give.
    pub control: String,
    /// The listener on this machine's network address: push services and webhooks.
    pub outside: String,
    /// The loopback listener: the relay (`{local}/relay/`) and Readwise.
    pub local: String,
    /// The secret the servers' relay client sends.
    pub relay_secret: String,
    /// The stand-in for OpenRouter's API (`tests/integration/router.py`), which the servers reach through
    /// `WORDPERCH_OPENROUTER_BASE`; `{openrouter}/models` is the public list (`WORDPERCH_OPENROUTER_MODELS_URL`).
    pub openrouter: String,
}

/// The fresh install's servers, in the same order as [`Descriptor::servers`], and its owner's session cookie.
#[derive(Debug, Deserialize)]
pub struct Fresh {
    pub servers: Vec<Server>,
    pub owner_cookie: String,
}

/// The OpenID Connect stand-in (`tests/integration/oidc_provider.py`): a test provider with a fixed test key.
#[derive(Debug, Deserialize)]
pub struct Oidc {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// What the sign-in button calls it.
    pub name: String,
    /// Members of this group are made the owner.
    pub admin_group: String,
    /// The stand-in's control URL: the next user, failures, logout tokens.
    pub control: String,
}

fn open() -> String {
    "open".into()
}

/// A synthetic Kavita account the stand-in knows.
#[derive(Debug, Clone, Deserialize)]
pub struct KavitaAccount {
    /// The API key that signs it in.
    pub key: String,
    pub username: String,
    pub password: String,
}

/// One running server.
#[derive(Debug, Deserialize)]
pub struct Server {
    pub name: String,
    pub kind: String,
    pub origin: String,
    pub database: PathBuf,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub startup_ms: Option<u64>,
    /// A recovery code this server's own `admin recover` issued against its own state before it started.
    #[serde(default)]
    pub recovery_code: Option<String>,
    /// The folder this server writes readers' Markdown automations under (`WORDPERCH_AUTOMATION_EXPORT_DIR`).
    #[serde(default)]
    pub exports: Option<PathBuf>,
    /// Which plugin package this server installs (#269): `wasm` where the front door runs plugins
    /// (unless `WORDPERCH_RUST_PLUGINS=off`), `jar` where Kotlin does. Unset, it follows [`Server::kind`].
    #[serde(default)]
    pub plugins: Option<String>,
}

impl Server {
    /// Whether this server runs WebAssembly plugins: the front door with its plugin host.
    pub fn runs_wasm(&self) -> bool {
        self.plugins
            .as_deref()
            .map_or(self.kind != "kotlin", |build| build == "wasm")
    }
}

impl Descriptor {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(serde_json::from_str(&text)?)
    }

    /// A Kavita account of the stand-in, by its role.
    pub fn account(&self, role: &str) -> anyhow::Result<&KavitaAccount> {
        self.kavita_accounts
            .get(role)
            .with_context(|| format!("the descriptor has no Kavita account {role} (run tests/integration/serve.py)"))
    }

    pub fn server(&self, name: Option<&str>) -> anyhow::Result<&Server> {
        match name {
            Some(name) => self
                .servers
                .iter()
                .find(|s| s.name == name)
                .with_context(|| format!("no server named {name}")),
            None => self.servers.first().context("the descriptor lists no server"),
        }
    }
}

/// The repository root, for the contract file.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
