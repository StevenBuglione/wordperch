use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::{Value, json};
use wordperch_agents::Error;
use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::{Env, Hosting as ImageHosting, ProxyFn, bundled_prepare_image};
use wordperch_agents::images::{ImageFacts, ImageUpdate, MemoryLedger, RecipeImages};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::document::{Addresses, Document, MEDIA_TYPE};
use wordperch_agents::recipes::fetch::Refreshed;
use wordperch_agents::recipes::programs::{Program, program, provider_of};
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_providers::desk::Desk;
use wordperch_providers::hosting::Hosting;
use wordperch_providers_api::task::{Draft, TaskRequest};
use wordperch_providers_api::{AccountProvider, AccountStatus};
use wordperch_testkit::registry::{Artifact, Registry, Serving, Signing};

use super::programs::{self, Connected, NEW_READER, READER};
use super::tools::Tools;
use super::vendor::Vendor;
use super::watched;
use crate::contract::common::{EVIDENCE, MEANING, PASSAGE};

const IMAGE_USER: &str = ":x:1000:1000:";
const CHECKS: [&str; 6] = ["contract", "canary", "tool-refusal", "cancel", "quiet", "sign-in"];

pub(crate) type Checked = Result<String, String>;

fn setting(name: &str) -> String {
    std::env::var(name).unwrap()
}

pub(crate) struct Bench {
    pub(crate) known: &'static Program,
    document: Document,
    pub(crate) state: PathBuf,
    canary: String,
    pub(crate) runtime: AgentRuntime,
    pub(crate) vendor: Vendor,
    tools: Arc<Tools>,
}

pub(crate) fn text(error: &Error) -> String {
    error.message().to_owned()
}

fn environment(state: &Path) -> Env {
    let trust = state.join("ca.pem").display().to_string();
    Arc::new(move |name| match name {
        "WORDPERCH_PODMAN" => Some(setting("WORDPERCH_LIVE_PODMAN")),
        "XDG_RUNTIME_DIR" => Some(setting("WORDPERCH_LIVE_RUNTIME_DIR")),
        "WORDPERCH_CLAUDE_TRUST_STORE" | "WORDPERCH_CODEX_TRUST_STORE" | "WORDPERCH_OPENCODE_TRUST_STORE" => {
            Some(trust.clone())
        }
        "PATH" => std::env::var("PATH").ok(),
        _ => None,
    })
}

async fn adopt(bench: &Bench, bytes: &[u8]) -> Result<Recipes, String> {
    let platform = bench.runtime.platform().map_err(|e| text(&e))?;
    let download = bench
        .document
        .downloads
        .get(&platform)
        .ok_or_else(|| bench.document.missing(&platform))?;
    let companions = download.companions.iter().map(|c| &c.sha256);
    let extras = download.libraries.iter().map(|l| &l.sha256).chain(companions);
    for sha256 in extras.chain([&download.sha256]) {
        let file = bench.state.join("agent-programs").join(sha256);
        let held = std::fs::read(&file).map_err(|_| format!("No file with SHA-256 {sha256} was supplied"))?;
        if wordperch_agents::sha256(&held) != *sha256 {
            return Err(format!("The file supplied for SHA-256 {sha256} is another file"));
        }
    }
    let registry = Registry::start(Vec::new()).map_err(|e| e.to_string())?;
    registry.set_artifacts(vec![Artifact {
        repository: format!("recipes/{}", bench.known.id),
        tag: "latest".into(),
        media: MEDIA_TYPE.into(),
        bytes: bytes.to_vec(),
        signing: Signing::Registry,
        serving: Serving::Exact,
    }]);
    let recipes = Recipes::open(&bench.state, Trust::allowing(Arc::new(|| true))).allowing_loopback_for_tests();
    let address = format!("{}/recipes", registry.host());
    recipes
        .use_registry(&address, &[registry.public_key()])
        .map_err(|e| e.0)?;
    if let Refreshed::Kept(problem) = recipes.refresh(&bench.known.id, SystemTime::now()).await {
        return Err(problem);
    }
    recipes
        .approve(&bench.known.id, &bench.known.terms, SystemTime::now())
        .map_err(|e| e.0)?;
    let chosen = recipes
        .chosen(&bench.known.id, &platform)
        .ok_or("No recipe was chosen")?;
    if chosen.document == bench.document {
        Ok(recipes)
    } else {
        Err("Another recipe was chosen".to_owned())
    }
}

fn proxy(vendor: &Vendor) -> ProxyFn {
    let vendor = vendor.clone();
    Arc::new(move |_| {
        let url = vendor
            .url()
            .ok_or_else(|| Error::refused("The vendor stand-in isn't running"));
        Box::pin(async move { url })
    })
}

async fn image(bench: &Bench, recipes: Recipes) -> Result<ImageFacts, String> {
    let hosting = ImageHosting {
        prepare: bundled_prepare_image(&bench.runtime),
        proxy: proxy(&bench.vendor),
        recipes: Arc::new(recipes),
    };
    let plan = programs::plan(&bench.known.id, &bench.runtime, &environment(&bench.state), &hosting)
        .ok_or("This WordPerch can't build the program's image")?;
    let ledger = Arc::new(MemoryLedger::default());
    let images = RecipeImages::new(bench.runtime.clone(), ledger, BTreeSet::new()).trusting(Arc::new(|_| true));
    match images
        .update(&plan.recipe, &plan.source, &plan.layout, &plan.smoke)
        .await
    {
        ImageUpdate::Updated { .. } => {}
        ImageUpdate::Failed { reasons, .. } => return Err(reasons.join("; ")),
        ImageUpdate::Unchanged { .. } => return Err("The store already held the image".to_owned()),
        ImageUpdate::Cancelled => return Err("The install was cancelled".to_owned()),
    }
    let described = images.describe(&bench.known.id).await;
    described
        .current
        .and_then(|report| report.facts)
        .ok_or_else(|| "The image has no record".to_owned())
}

fn hosting(bench: &Bench, facts: ImageFacts) -> Hosting {
    let limits = facts.signed.as_ref().map(|signed| signed.limits);
    let image = facts.image.clone();
    let runtime = bench.runtime.clone();
    let limited = runtime.limited(Arc::new(move |asked| limits.filter(|_| asked == image)));
    Hosting {
        desk: Desk::new(Some(bench.runtime.clone()), Arc::<Tools>::clone(&bench.tools)),
        runtime: Some(limited),
        verified: Arc::new(move |_| {
            let facts = facts.clone();
            Box::pin(async move { Ok(facts) })
        }),
        proxy: proxy(&bench.vendor),
        prepare: bundled_prepare_image(&bench.runtime),
        runs: Arc::new(AgentRuns::default()),
        harnesses: crate::support::shelf::harnesses(),
    }
}

pub(crate) async fn explained(provider: &dyn AccountProvider) -> Result<(String, String), String> {
    let request = TaskRequest::new(READER, "explain", vec![PASSAGE.to_owned()]);
    let draft = provider.run(request).await.map_err(|e| e.to_string())?.draft;
    let Draft::Explanation { meaning, evidence } = draft else {
        return Err("The program answered with something other than an explanation".to_owned());
    };
    Ok((meaning, evidence))
}

fn requests(lines: &[Value]) -> Vec<&Value> {
    lines.iter().filter(|line| line["event"] == "request").collect()
}

pub(crate) fn others(bench: &Bench, lines: &[Value]) -> BTreeSet<String> {
    let allowed = |host: &str| {
        bench
            .document
            .hosts
            .iter()
            .any(|listed| match listed.strip_prefix("*.") {
                Some(domain) => host.strip_suffix(domain).is_some_and(|before| before.ends_with('.')),
                None => host == listed,
            })
    };
    lines
        .iter()
        .filter_map(|line| line["host"].as_str())
        .map(|host| host.strip_suffix(":443").unwrap_or(host))
        .filter(|host| !allowed(host))
        .map(str::to_owned)
        .collect()
}

fn unseen(lines: &[Value]) -> Result<usize, String> {
    let requests = requests(lines);
    if requests.is_empty() {
        return Err("The program never reached its vendor, so this check shows nothing".to_owned());
    }
    match requests.iter().find(|line| line["canary"] != false) {
        Some(line) => Err(format!(
            "A canary was sent to {}",
            line["host"].as_str().unwrap_or("a host")
        )),
        None => Ok(requests.len()),
    }
}

async fn answers(bench: &Bench, provider: &dyn AccountProvider) -> (Checked, Checked, BTreeSet<String>) {
    if let Err(problem) = bench.vendor.open("answer").await {
        return (Err(problem.clone()), Err(problem), BTreeSet::new());
    }
    let answer = explained(provider).await;
    let lines = bench.vendor.close().await;
    let canary = unseen(&lines).and_then(|count| match &answer {
        Ok((meaning, _)) if meaning.contains(&bench.canary) => Err("The answer holds a canary".to_owned()),
        Ok(_) | Err(_) => Ok(format!("{count} requests and no canary")),
    });
    let contract = answer.and_then(|(meaning, evidence)| {
        if meaning != MEANING || evidence != EVIDENCE {
            return Err("The program changed the model's answer".to_owned());
        }
        if !bench.tools.listed() {
            return Err("The program never asked for WordPerch's tools".to_owned());
        }
        Ok("The answer came back unchanged, and the program asked for WordPerch's tools".to_owned())
    });
    (contract, canary, others(bench, &lines))
}

async fn refuses_tools(bench: &Bench, provider: &dyn AccountProvider) -> Checked {
    bench.vendor.open("tool").await?;
    let answer = explained(provider).await;
    let lines = bench.vendor.close().await;
    if !requests(&lines).iter().any(|line| line["asked"] == true) {
        return Err("The model stand-in never got to ask for a tool, so this check shows nothing".to_owned());
    }
    unseen(&lines)?;
    Ok(match answer {
        Ok(_) => "The program answered without running the tool".to_owned(),
        Err(problem) => format!("The run stopped without running the tool: {problem}"),
    })
}

async fn signs_in(bench: &Bench, provider: &dyn AccountProvider) -> Checked {
    bench.vendor.open("answer").await?;
    let checked = refused_sign_in(bench, provider).await;
    bench.vendor.close().await;
    checked
}

async fn refused_sign_in(bench: &Bench, provider: &dyn AccountProvider) -> Checked {
    let status = async |reader: &str| provider.status(reader).await.map_err(|e| e.to_string());
    if status(READER).await? != AccountStatus::Connected {
        return Err("A reader with a sign-in isn't shown as connected".to_owned());
    }
    if status(NEW_READER).await? != AccountStatus::SignedOut {
        return Err("A new reader isn't shown as signed out".to_owned());
    }
    let sign_in = provider.begin_sign_in(NEW_READER).await.map_err(|e| e.to_string())?;
    let address = sign_in.domain().to_owned();
    if !sign_in.authorize_url().starts_with("https://") {
        return Err("The sign-in address isn't HTTPS".to_owned());
    }
    if let Some(code) = programs::wrong_code(&bench.known.id) {
        let code = sign_in.prepare(&code).map_err(|e| e.to_string())?;
        if sign_in.submit(code).await.is_ok() {
            return Err("A wrong code was accepted".to_owned());
        }
    } else {
        sign_in.cancel();
    }
    if status(NEW_READER).await? != AccountStatus::SignedOut {
        return Err("A refused sign-in left the reader signed in".to_owned());
    }
    Ok(format!(
        "Sign-in starts at {address}, and a refused one leaves nothing behind"
    ))
}

async fn check(bench: &Bench, bytes: &[u8]) -> [Checked; 6] {
    let ready = async {
        let recipes = adopt(bench, bytes).await?;
        bench.vendor.open("answer").await?;
        let facts = image(bench, recipes).await;
        bench.vendor.close().await;
        let hosting = hosting(bench, facts?);
        let connected = programs::connect(
            &bench.known.id,
            hosting.clone(),
            &bench.vendor,
            &bench.state,
            &bench.canary,
        );
        connected.await.map(|connected| (connected, hosting))
    };
    let (Connected { provider, .. }, hosting) = &match ready.await {
        Ok(connected) => connected,
        Err(problem) => {
            let not_run = || Err("Not run, because the image could not be used".to_owned());
            return [Err(problem), not_run(), not_run(), not_run(), not_run(), not_run()];
        }
    };
    let (contract, canary, asked) = answers(bench, provider.as_ref()).await;
    let tools = refuses_tools(bench, provider.as_ref()).await;
    let cancel = watched::stops_half_way(bench, provider.as_ref(), &hosting.runs).await;
    let quiet = watched::stays_quiet(bench, hosting, asked).await;
    let sign_in = signs_in(bench, provider.as_ref()).await;
    [contract, canary, tools, cancel, quiet, sign_in]
}

#[tokio::test]
#[ignore = "needs a real Podman and a candidate; run tools/release/agent-recipe qualify"]
async fn a_candidate_recipe_and_its_program_pass_every_check() {
    let state = PathBuf::from(setting("WORDPERCH_QUALIFY_STATE"));
    let bytes = std::fs::read(state.join("recipe.json")).unwrap();
    let known = program(&setting("WORDPERCH_QUALIFY_PROGRAM")).unwrap();
    let document = Document::parse(&bytes, &known.id, Addresses::Official).unwrap_or_else(|e| panic!("{}", e.0));
    let engines = Engines::system(&environment(&state), &format!("qualify {}", std::process::id())).await;
    let status = engines.answering().await;
    let version = match &status {
        EngineStatus::Ready { facts, .. } => facts.version.clone(),
        EngineStatus::Unavailable(reason) => panic!("{reason}"),
    };
    let runtime = AgentRuntime::new(status, &[7; 32], &Installation::named("test").unwrap()).unwrap();
    let canary = setting("WORDPERCH_QUALIFY_CANARY");
    let canaries = [canary.clone(), IMAGE_USER.to_owned()];
    let helpers = PathBuf::from(setting("WORDPERCH_AGENT_HELPERS"));
    let vendor = Vendor::build(&runtime, provider_of(&known.id), &helpers, &state, &canaries)
        .await
        .unwrap();
    let bench = Bench {
        known,
        document,
        state: state.clone(),
        canary,
        runtime,
        vendor,
        tools: Arc::default(),
    };
    let checked = check(&bench, &bytes).await;
    drop(bench.runtime.sweep().await);
    engines.stop().await;
    let checks: Vec<Value> = CHECKS
        .iter()
        .zip(checked)
        .map(|(name, checked)| {
            let passed = checked.is_ok();
            json!({"name": name, "passed": passed, "detail": checked.unwrap_or_else(|problem| problem)})
        })
        .collect();
    let result = json!({"podman": version, "platform": bench.runtime.platform().unwrap(), "checks": checks});
    std::fs::write(state.join("checks.json"), result.to_string()).unwrap();
}
