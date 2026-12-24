use workspace_hack as _;

pub mod age;
pub mod client;
pub mod clock;
pub mod compare;
pub mod contract;
pub mod database;
pub mod golden;
pub mod json;
pub mod large;
pub mod load;
pub mod receivers;
pub mod suite;

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Descriptor {
    pub servers: Vec<Server>,
    pub owner_cookie: String,
    pub reader_cookie: String,
    pub book: String,
    #[serde(default)]
    pub oidc: Option<Oidc>,
    #[serde(default)]
    pub kavita_accounts: std::collections::BTreeMap<String, KavitaAccount>,
    #[serde(default = "open")]
    pub reader_admission: String,
    #[serde(default)]
    pub expired_invitation: Option<String>,
    #[serde(default)]
    pub kavita: String,
    #[serde(default)]
    pub fresh: Option<Fresh>,
    #[serde(default)]
    pub receivers: Option<Receivers>,
    #[serde(default)]
    pub plugin_fixtures: std::collections::BTreeMap<String, PluginFixture>,
    #[serde(default)]
    pub prepared_at: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PluginFixture {
    pub wasm: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Receivers {
    pub control: String,
    pub outside: String,
    pub local: String,
    pub relay_secret: String,
    pub openrouter: String,
}

#[derive(Debug, Deserialize)]
pub struct Fresh {
    pub servers: Vec<Server>,
    pub owner_cookie: String,
}

#[derive(Debug, Deserialize)]
pub struct Oidc {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub name: String,
    pub admin_group: String,
    pub control: String,
}

fn open() -> String {
    "open".into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct KavitaAccount {
    pub key: String,
    pub username: String,
    pub password: String,
}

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
    #[serde(default)]
    pub recovery_code: Option<String>,
    #[serde(default)]
    pub exports: Option<PathBuf>,
}

impl Descriptor {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(serde_json::from_str(&text)?)
    }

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

pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
