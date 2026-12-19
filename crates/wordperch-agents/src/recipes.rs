use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde::Serialize;

use crate::Refused;
use crate::egress::EgressPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum LaunchMode {
    #[serde(rename = "STREAM_JSON")]
    StreamJson,
    #[serde(rename = "ACP")]
    Acp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SignInMethod {
    #[serde(rename = "PASTE_CODE")]
    PasteCode,
    #[serde(rename = "DEVICE_CODE")]
    DeviceCode,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes a reference")]
fn is_true(value: &bool) -> bool {
    *value
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes a reference")]
fn is_1024(value: &i64) -> bool {
    *value == 1024
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes a reference")]
fn is_256(value: &i64) -> bool {
    *value == 256
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessRecipe {
    pub program: String,
    pub version: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_image: Option<String>,
    pub launch: LaunchMode,
    pub egress: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    pub sign_in: SignInMethod,
    #[serde(skip_serializing_if = "is_true")]
    pub unmodified: bool,
    #[serde(rename = "memoryMiB", skip_serializing_if = "is_1024")]
    pub memory_mib: i64,
    #[serde(skip_serializing_if = "is_256")]
    pub processes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRecipe {
    pub program: String,
    pub version: String,
    pub sha256: String,
    pub revision: String,
    pub base_image: Option<String>,
}

impl ImageRecipe {
    pub fn tag(&self) -> String {
        format!(
            "localhost/wordperch-{}:{}-{}",
            self.program, self.version, self.revision
        )
    }
}

impl HarnessRecipe {
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn image_recipe(&self) -> Result<ImageRecipe, Refused> {
        let published = self.sha256.clone().ok_or_else(|| {
            Refused::new(format!(
                "{} publishes only a signature, which WordPerch cannot check yet",
                self.program
            ))
        })?;
        let revision = crate::sha256(self.json().as_bytes())[..12].to_owned();
        Ok(ImageRecipe {
            program: self.program.clone(),
            version: self.version.clone(),
            sha256: published,
            revision,
            base_image: self.base_image.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: String,
    pub label: String,
    pub recipe: Option<HarnessRecipe>,
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

fn recipe(program: &str, version: &str, source: &str, sha256: &str, launch: LaunchMode) -> HarnessRecipe {
    HarnessRecipe {
        program: program.into(),
        version: version.into(),
        source: source.into(),
        sha256: Some(sha256.into()),
        signature: None,
        base_image: None,
        launch,
        egress: Vec::new(),
        tools: Vec::new(),
        sign_in: SignInMethod::PasteCode,
        unmodified: true,
        memory_mib: 1024,
        processes: 256,
    }
}

pub fn claude() -> Declaration {
    let mut recipe = recipe(
        "claude",
        "2.1.337",
        "https://downloads.claude.ai/claude-code-releases/2.1.337/",
        "e102f5752019657477a0f39f9c8eed2bab7bf99e6adbbe4be10f939a8990e282",
        LaunchMode::StreamJson,
    );
    recipe.egress = strings(&[
        "anthropic.com",
        "*.anthropic.com",
        "claude.ai",
        "*.claude.ai",
        "claude.com",
        "*.claude.com",
    ]);
    Declaration {
        id: "claude".into(),
        label: "Claude".into(),
        recipe: Some(recipe),
    }
}

pub fn codex() -> Declaration {
    let mut recipe = recipe(
        "codex",
        "0.177.4",
        "https://github.com/openai/codex/releases/download/rust-v0.177.4/codex-x86_64-unknown-linux-musl.tar.gz",
        "ce7f935d57c42f85e579062da33705e99bd1f88dd174d2abd866db077e63d22c",
        LaunchMode::StreamJson,
    );
    recipe.egress = strings(&["openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"]);
    recipe.sign_in = SignInMethod::DeviceCode;
    Declaration {
        id: "codex".into(),
        label: "ChatGPT plan with Codex".into(),
        recipe: Some(recipe),
    }
}

pub fn open_code() -> Declaration {
    let mut recipe = recipe(
        "opencode",
        "2.5.1",
        "https://github.com/anomalyco/opencode/releases/download/v2.5.1/opencode-linux-x64.tar.gz",
        "44fb9fb3de611c98ea42a1f5b5fc016952044f69afafd392b86f867b64291def",
        LaunchMode::Acp,
    );
    recipe.egress = strings(&["openrouter.ai"]);
    Declaration {
        id: "openrouter".into(),
        label: "OpenRouter".into(),
        recipe: Some(recipe),
    }
}

pub fn built_in() -> Vec<Declaration> {
    vec![claude(), codex(), open_code()]
}

pub fn harnesses() -> Vec<crate::status::Harness> {
    let claude = claude();
    claude
        .recipe
        .map(|r| crate::status::Harness::new(&r.program, &claude.label, &r.version))
        .into_iter()
        .collect()
}

#[expect(clippy::expect_used, reason = "fixed patterns")]
static HOOK_HOST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "^(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*\\.[a-z][a-z0-9-]*$",
    )
    .expect("pattern")
});

pub type DeclarationsFn = Arc<dyn Fn() -> Vec<Declaration> + Send + Sync>;
pub type HookHostsFn = Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

#[derive(Clone)]
pub struct EgressPlans {
    declarations: DeclarationsFn,
    hook_hosts: HookHostsFn,
    open_web: bool,
}

impl std::fmt::Debug for EgressPlans {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EgressPlans")
    }
}

impl EgressPlans {
    pub fn new(declarations: DeclarationsFn, open_web: bool) -> Self {
        Self {
            declarations,
            hook_hosts: Arc::new(|_| Vec::new()),
            open_web,
        }
    }

    pub fn built_in(open_web: bool) -> Self {
        Self::new(Arc::new(built_in), open_web)
    }

    pub fn providers(&self) -> Vec<String> {
        (self.declarations)()
            .into_iter()
            .filter(|d| d.recipe.is_some())
            .map(|d| d.id)
            .collect()
    }

    pub fn label(&self, provider: &str) -> String {
        (self.declarations)()
            .into_iter()
            .find(|d| d.id == provider)
            .map_or_else(|| provider.to_owned(), |d| d.label)
    }

    pub fn policy(&self, provider: &str) -> Option<EgressPolicy> {
        let recipe = (self.declarations)().into_iter().find(|d| d.id == provider)?.recipe?;
        let hooks = (self.hook_hosts)(provider)
            .into_iter()
            .map(|h| h.trim().to_lowercase())
            .filter(|h| HOOK_HOST.is_match(h));
        let mut hosts: Vec<String> = Vec::new();
        for host in recipe.egress.into_iter().chain(hooks) {
            if !hosts.contains(&host) {
                hosts.push(host);
            }
        }
        if hosts.is_empty() && !self.open_web {
            return None;
        }
        EgressPolicy::new(hosts, self.open_web).ok()
    }
}

pub fn open_web(value: Option<&str>) -> Result<bool, String> {
    match value.map_or("", str::trim) {
        "" | "off" => Ok(false),
        "on" => Ok(true),
        other => Err(format!("WORDPERCH_AGENT_OPEN_WEB must be on or off, not {other}")),
    }
}
