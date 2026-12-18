//! `wordperch agents check` (#208; M10 slice S2d, Kotlin `AgentCheck`): whether this build can offer each provider
//! in `WORDPERCH_AI_PROVIDERS` on this host, before the household update lists any. It never signs in, uses no
//! account and changes no reader data, and it needs none of the server's own settings.
//!
//! For an agent program it does what the server would: it finds the rootless engine, starts the egress proxy, then
//! builds, qualifies and verifies the program's image from the owner's installation. The image stays on the engine,
//! so the server's own first check finds it. The ledger is temporary, and the proxies are removed at the end.
//!
//! The answer is one compact JSON object with Kotlin's keys in Kotlin's order: `ready`, an `environment` failure (no
//! engine, no proxy, no image) that leaves every provider off, `providers` with each one's `ready` and `reason`, then
//! what was found on the way (`engine`, `proxy`, and `<program>Version`, `<program>Sha256`, `<program>Image`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::{Map, Value};
use wordperch_agents::discovery::{self, EngineSocket, EngineStatus};
use wordperch_agents::host::{self, CODEX_WAITING, Egress, Env, Hosting, Images, OPENCODE_WAITING, PlanSource};
use wordperch_agents::recipes::{self, EgressPlans};
use wordperch_agents::runtime::AgentRuntime;
use wordperch_agents::supervisor::ImageFn;
use wordperch_agents::updates::Outcome;
use wordperch_domain::kotlin;

use super::accounts::OPENAI_WAITING;
use super::router::RouterRoute;

/// The providers this build can list.
pub const SUPPORTED: [&str; 3] = ["openrouter", "claude", "codex"];
/// The providers that run in the agent runtime.
const AGENTS: [&str; 3] = ["claude", "codex", "openrouter"];
/// What OpenRouter's one route needs before the server's own check of it.
const ROUTE: [&str; 3] = [
    "WORDPERCH_OPENROUTER_MODEL",
    "WORDPERCH_OPENROUTER_ENDPOINT",
    "WORDPERCH_OPENROUTER_CEILING_USD",
];
/// Why no agent program can run here (the server's own refusal names Claude; this one names the host).
pub const NO_ENGINE: &str = "AI agents need a rootless Docker or Podman on this host, and none is ready";

/// A helper image on a runtime, built when first needed: the egress proxy's or the volume helper's.
pub type ImageMaker = Arc<dyn Fn(&AgentRuntime) -> ImageFn + Send + Sync>;

/// One provider's answer: `None` when it can be offered, otherwise why not.
type Results = Vec<(String, Option<String>)>;

/// What the check reads and where it looks. [`Check::system`] is the command's; tests point it at a fake engine.
#[derive(Clone)]
pub struct Check {
    pub env: Env,
    /// Where an engine may listen, in order of preference.
    pub places: Vec<EngineSocket>,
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
    /// The command's: this process's environment, the engine's standard places, the built-in plans and the helpers
    /// that ship with the server.
    pub fn system() -> Self {
        let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
        Self {
            places: discovery::standard(&*env),
            env,
            plans: super::plans::source(),
            egress_image: Arc::new(host::bundled_egress_image),
            prepare_image: Arc::new(host::bundled_prepare_image),
        }
    }

    /// The answer as one compact JSON line, with progress given to `log`. `Err` when the check itself can't run,
    /// such as a mistyped `WORDPERCH_AGENT_OPEN_WEB`: Kotlin's command then fails with that message.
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

    /// The engine, the proxy and each agent's image, in order. Returns why the host can't run agents, or `None`.
    async fn agent_checks(
        &self,
        agents: &[String],
        results: &mut Results,
        facts: &mut Map<String, Value>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        log("Looking for a rootless Docker or Podman");
        let status = discovery::detect(&self.places, false, discovery::current_uid()).await;
        let EngineStatus::Ready { facts: engine, .. } = &status else {
            return Ok(Some(NO_ENGINE.to_owned()));
        };
        let kind = format!("{:?}", engine.kind).to_lowercase();
        facts.insert("engine".into(), Value::String(format!("{kind} {}", engine.version)));
        log("Starting the egress proxy");
        let open_web = recipes::open_web((self.env)("WORDPERCH_AGENT_OPEN_WEB").as_deref())?;
        // The proxy mounts no volume, so its key never names anything that lasts.
        let runtime = AgentRuntime::new(status.clone(), &random_key()).map_err(|e| e.0)?;
        let image = (self.egress_image)(&runtime);
        let egress = Egress::supervised(
            runtime,
            EgressPlans::built_in(open_web),
            image,
            Arc::new(SystemTime::now),
        );
        let checked = self.with_proxy(&status, &egress, agents, results, facts, log).await;
        egress.close().await;
        checked
    }

    /// The proxy for each agent, then each image with a temporary ledger, removed afterwards.
    async fn with_proxy(
        &self,
        status: &EngineStatus,
        egress: &Egress,
        agents: &[String],
        results: &mut Results,
        facts: &mut Map<String, Value>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        for agent in agents {
            if let Err(failure) = egress.url(agent).await {
                return Ok(Some(format!("The egress proxy did not start: {}", failure.message())));
            }
        }
        facts.insert("proxy".into(), Value::String("started".into()));
        let ledger = temporary_folder()?;
        // Only smoke-test volumes are named with this key; nothing reader-owned is touched.
        let checked = match AgentRuntime::new(status.clone(), &random_key()) {
            Ok(runtime) => {
                let hosting = Hosting {
                    prepare: (self.prepare_image)(&runtime),
                    proxy: egress.proxy(),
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
        let _ = std::fs::remove_dir_all(&ledger);
        checked
    }
}

/// Builds, qualifies and verifies each agent's image, recording its version, digest and image.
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

/// `WORDPERCH_AI_PROVIDERS` as Kotlin reads it: trimmed, lowercased, without blanks or repeats.
fn listed(env: &Env) -> Vec<String> {
    let mut listed: Vec<String> = Vec::new();
    for name in env("WORDPERCH_AI_PROVIDERS").unwrap_or_default().split(',') {
        let name = kotlin::trim(name).to_lowercase();
        if !name.is_empty() && !listed.contains(&name) {
            listed.push(name);
        }
    }
    listed
}

/// Why `id` can't be offered whatever the host, or `None`.
fn reason(id: &str, env: &Env) -> Option<String> {
    let blank = |name: &str| env(name).is_none_or(|v| kotlin::is_blank(&v));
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
            // The server's own check of the route, so a ceiling of 0 or a malformed model is reported here.
            if let Err(reason) = RouterRoute::from_env(&|name| env(name)) {
                return Some(reason);
            }
            blank("WORDPERCH_OPENCODE_ARCHIVE").then(|| OPENCODE_WAITING.to_owned())
        }
        // Codex's image comes only from the archive the owner placed (#170): without it, only Codex waits.
        "codex" => blank("WORDPERCH_CODEX_ARCHIVE").then(|| CODEX_WAITING.to_owned()),
        _ => None,
    }
}

/// The program each agent-backed provider runs: readers' OpenRouter keys run through OpenCode (#157).
fn program(provider: &str) -> &str {
    if provider == "openrouter" { "opencode" } else { provider }
}

fn random_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    let _ = getrandom::fill(&mut key);
    key
}

/// A new private folder for the check's image ledger (Kotlin `Files.createTempDirectory("wordperch-agent-check")`).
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
