use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::egress::EgressPolicy;
use crate::{Refused, matches, pattern};

pub mod book;
pub mod candidate;
pub mod document;
pub mod fetch;
pub mod programs;
pub mod supplied;
pub mod supply;
mod view;

use book::{Recipes, SignedRecipe};
use document::{AMD64, Addresses, Companion, Document, Library};
use programs::{PROGRAMS, Program};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchMode {
    #[serde(rename = "STREAM_JSON")]
    StreamJson,
    #[serde(rename = "ACP")]
    Acp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub libraries: Vec<Library>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<Companion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRecipe {
    pub program: String,
    pub version: String,
    pub sha256: String,
    pub revision: String,
    pub base_image: Option<String>,
    pub signed: Option<SignedRecipe>,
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
            signed: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: String,
    pub label: String,
    pub recipe: Option<HarnessRecipe>,
}

static BUNDLED: LazyLock<Vec<Document>> = LazyLock::new(|| {
    [
        ("claude", include_str!("../recipes/claude.json")),
        ("codex", include_str!("../recipes/codex.json")),
        ("opencode", include_str!("../recipes/opencode.json")),
    ]
    .into_iter()
    .filter_map(|(program, text)| Document::parse(text.as_bytes(), program, Addresses::Official).ok())
    .collect()
});

pub fn bundled(program: &str) -> Option<&'static Document> {
    BUNDLED.iter().find(|d| d.program == program)
}

fn declaration(program: &Program) -> Declaration {
    Declaration {
        id: program.provider.to_string(),
        label: program.label.to_string(),
        recipe: bundled(&program.id).and_then(|d| d.harness(AMD64)),
    }
}

pub fn built_in() -> Vec<Declaration> {
    PROGRAMS.iter().map(declaration).collect()
}

pub fn harnesses(recipes: &Recipes, platform: &str) -> Vec<crate::status::Harness> {
    recipes
        .programs()
        .iter()
        .filter_map(|program| {
            let chosen = recipes.chosen(&program.id, platform)?;
            Some(crate::status::Harness::new(
                &program.id,
                &program.label,
                &chosen.document.version,
            ))
        })
        .collect()
}

static HOST: LazyLock<Option<Regex>> = LazyLock::new(|| {
    pattern("^(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*\\.[a-z][a-z0-9-]*$")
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
            .filter(|h| matches(&HOST, h));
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
