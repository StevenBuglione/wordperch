use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::{Map, Value};
use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::{self, Egress, Env, Hosting, Images, PlanSource};
use wordperch_agents::recipes::book::Recipes;
use wordperch_agents::recipes::{self, EgressPlans};
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::{Engines, EnginesFn};
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::updates::Outcome;
use wordperch_core::utf16;
use wordperch_harness_api::Harnesses;

use super::accounts::OPENAI_WAITING;
use super::router::RouterRoute;

pub const SUPPORTED: [&str; 3] = ["openrouter", "claude", "codex"];
const AGENTS: [&str; 3] = ["claude", "codex", "openrouter"];
const ROUTE: [&str; 3] = [
    "WORDPERCH_OPENROUTER_MODEL",
    "WORDPERCH_OPENROUTER_ENDPOINT",
    "WORDPERCH_OPENROUTER_CEILING_USD",
];
pub const NO_ENGINE: &str = "AI agents need Podman on this host, and it isn't ready";

pub type ImageMaker = Arc<dyn Fn(&AgentRuntime) -> ImageFn + Send + Sync>;

type Results = Vec<(String, Option<String>)>;

#[derive(Clone)]
pub struct Check {
    pub env: Env,
    pub engines: EnginesFn,
    pub plans: PlanSource,
    pub egress_image: ImageMaker,
    pub prepare_image: ImageMaker,
}

impl std::fmt::Debug for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentCheck")
    }
}

impl Check {
    pub fn system(harnesses: Arc<dyn Harnesses>) -> Self {
        let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
        Self {
            engines: private_engines(&env),
            env,
            plans: super::plans::source(harnesses),
            egress_image: Arc::new(host::bundled_egress_image),
            prepare_image: Arc::new(host::bundled_prepare_image),
        }
    }

    pub async fn run(&self, log: &(dyn Fn(&str) + Sync)) -> Result<String, String> {
        let mut results: Results = listed(&self.env)
            .into_iter()
            .map(|id| {
                let reason = reason(&id, &self.env);
                (id, reason)
            })
            .collect();
        let agents: Vec<String> = results
            .iter()
            .filter(|(id, reason)| AGENTS.contains(&id.as_str()) && reason.is_none())
            .map(|(id, _)| id.clone())
            .collect();
        let mut facts = Map::new();
        let environment = if agents.is_empty() {
            None
        } else {
            self.agent_checks(&agents, &mut results, &mut facts, log).await?
        };
        let mut answer = Map::new();
        answer.insert(
            "ready".into(),
            Value::Bool(environment.is_none() && results.iter().any(|(_, r)| r.is_none())),
        );
        if let Some(environment) = &environment {
            answer.insert("environment".into(), Value::String(environment.clone()));
        }
        let mut providers = Map::new();
        for (id, reason) in results {
            let mut provider = Map::new();
            provider.insert("ready".into(), Value::Bool(environment.is_none() && reason.is_none()));
            if let Some(reason) = reason.or_else(|| environment.clone()) {
                provider.insert("reason".into(), Value::String(reason));
            }
            providers.insert(id, Value::Object(provider));
        }
        answer.insert("providers".into(), Value::Object(providers));
        answer.extend(facts);
        Ok(Value::Object(answer).to_string())
    }

    async fn agent_checks(
        &self,
        agents: &[String],
        results: &mut Results,
        facts: &mut Map<String, Value>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        log("Starting a private Podman service");
        let engines = (self.engines)().await;
        let checked = self.on_engine(&engines, agents, results, facts, log).await;
        engines.stop().await;
        checked
    }

    async fn on_engine(
        &self,
        engines: &Engines,
        agents: &[String],
        results: &mut Results,
        facts: &mut Map<String, Value>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        let status = engines.detect().await;
        let engine = match &status {
            EngineStatus::Ready { facts, .. } => facts,
            EngineStatus::Unavailable(reason) => return Ok(Some(reason.clone())),
        };
        facts.insert("engine".into(), Value::String(format!("podman {}", engine.version)));
        log("Starting the egress proxy");
        let open_web = recipes::open_web((self.env)("WORDPERCH_AGENT_OPEN_WEB").as_deref())?;
        let runtime = AgentRuntime::new(status.clone(), &random_key(), &checking()?).map_err(|e| e.0)?;
        let image = (self.egress_image)(&runtime);
        let egress = Egress::supervised(
            runtime,
            EgressPlans::built_in(open_web),
            image,
            Arc::new(SystemTime::now),
        );
        let engine = Engine {
            status: &status,
            egress: &egress,
        };
        let checked = self.with_proxy(engine, agents, results, facts, log).await;
        egress.close().await;
        checked
    }

    async fn with_proxy(
        &self,
        engine: Engine<'_>,
        agents: &[String],
        results: &mut Results,
        facts: &mut Map<String, Value>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        let Engine { status, egress } = engine;
        for agent in agents {
            if let Err(failure) = egress.url(agent).await {
                return Ok(Some(format!("The egress proxy did not start: {}", failure.message())));
            }
        }
        facts.insert("proxy".into(), Value::String("started".into()));
        let checking = checking()?;
        let ledger = temporary_folder()?;
        let checked = match AgentRuntime::new(status.clone(), &random_key(), &checking) {
            Ok(runtime) => {
                let hosting = Hosting {
                    prepare: (self.prepare_image)(&runtime),
                    proxy: egress.proxy(),
                    recipes: Arc::new(Recipes::only_bundled()),
                };
                let images = Images::manual(
                    runtime,
                    &ledger,
                    Arc::clone(&self.plans),
                    Arc::clone(&self.env),
                    hosting,
                );
                images_checks(&images, agents, results, facts, log).await
            }
            Err(refused) => Err(refused.0),
        };
        drop(std::fs::remove_dir_all(&ledger));
        checked
    }
}

#[derive(Clone, Copy)]
struct Engine<'a> {
    status: &'a EngineStatus,
    egress: &'a Egress,
}

async fn images_checks(
    images: &Images,
    agents: &[String],
    results: &mut Results,
    facts: &mut Map<String, Value>,
    log: &(dyn Fn(&str) + Sync),
) -> Result<Option<String>, String> {
    let Images::Managed { updates, .. } = images else {
        return Ok(Some(NO_ENGINE.to_owned()));
    };
    for provider in agents {
        let agent = program(provider);
        log(&format!("Building and qualifying the {agent} image"));
        if !updates.programs().iter().any(|p| p == agent) {
            if let Some((_, reason)) = results.iter_mut().find(|(id, _)| id == provider) {
                *reason = Some(format!("This build has no image recipe for {agent}"));
            }
            continue;
        }
        let update = updates.check_now(agent).await.ok();
        if !update
            .as_ref()
            .is_some_and(|u| matches!(u.outcome, Outcome::Updated | Outcome::Unchanged))
        {
            let reasons = update.map_or_default(|u| u.reasons.join("; "));
            let reasons = if reasons.is_empty() {
                "no result".to_owned()
            } else {
                reasons
            };
            return Ok(Some(format!("The {agent} image did not qualify: {reasons}")));
        }
        let verified = match images.verified(agent).await {
            Ok(verified) => verified,
            Err(failure) => return Ok(Some(format!("The {agent} image did not verify: {}", failure.message()))),
        };
        facts.insert(format!("{agent}Version"), Value::String(verified.version));
        facts.insert(format!("{agent}Sha256"), Value::String(verified.sha256));
        facts.insert(format!("{agent}Image"), Value::String(verified.image));
    }
    Ok(None)
}

fn private_engines(env: &Env) -> EnginesFn {
    let env = Arc::clone(env);
    Arc::new(move || {
        let env = Arc::clone(&env);
        Box::pin(async move { Engines::system(&env, &format!("check {}", std::process::id())).await })
    })
}

fn listed(env: &Env) -> Vec<String> {
    let mut listed: Vec<String> = Vec::new();
    for name in env("WORDPERCH_AI_PROVIDERS").unwrap_or_default().split(',') {
        let name = utf16::trim(name).to_lowercase();
        if !name.is_empty() && !listed.contains(&name) {
            listed.push(name);
        }
    }
    listed
}

fn reason(id: &str, env: &Env) -> Option<String> {
    let blank = |name: &str| env(name).is_none_or(|v| utf16::is_blank(&v));
    if id == "openai" {
        return Some(OPENAI_WAITING.to_owned());
    }
    if !SUPPORTED.contains(&id) {
        return Some(format!("This build of WordPerch doesn't offer {id}"));
    }
    match id {
        "openrouter" => {
            let missing: Vec<&str> = ROUTE.into_iter().filter(|name| blank(name)).collect();
            if !missing.is_empty() {
                return Some(format!("OpenRouter needs {}", missing.join(", ")));
            }
            if let Err(reason) = RouterRoute::from_env(&|name| env(name)) {
                return Some(reason);
            }
            blank("WORDPERCH_OPENCODE_ARCHIVE").then(|| waiting("opencode"))
        }
        "codex" => blank("WORDPERCH_CODEX_ARCHIVE").then(|| waiting("codex")),
        _ => None,
    }
}

fn waiting(program: &str) -> String {
    let version = recipes::bundled(program).map_or("", |recipe| recipe.version.as_str());
    host::waiting(program, version)
}

fn program(provider: &str) -> &str {
    if provider == "openrouter" { "opencode" } else { provider }
}

fn checking() -> Result<Installation, String> {
    Installation::named("check").map_err(|refused| refused.0)
}

fn random_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    let _ = getrandom::fill(&mut key);
    key
}

fn temporary_folder() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt as _;
    let mut suffix = [0u8; 8];
    let _ = getrandom::fill(&mut suffix);
    let folder = std::env::temp_dir().join(format!("wordperch-agent-check{}", u64::from_le_bytes(suffix)));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(folder)
}
