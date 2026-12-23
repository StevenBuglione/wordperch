use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::sync::mpsc;
use wordperch_contract::types as t;

use crate::Error;
use crate::discovery::{self, EngineStatus};
use crate::images::{FileLedger, ImageFacts, ImageLedger, ProgramImages, RecipeImages};
use crate::recipes::book::{Recipes, SignedRecipe, Trust};
use crate::recipes::document::AMD64;
use crate::recipes::programs::provider_of;
use crate::recipes::{self, EgressPlans};
use crate::runs::AgentRuns;
use crate::runtime::{AgentRuntime, Installation, LimitsFn, VOLUME_KEY, volume_key};
use crate::sandbox::Role;
use crate::service::Engines;
use crate::status::{HarnessesFn, Probe, ViewParts};
use crate::supervisor::{Clock, EgressState, EgressSupervisor, ImageFn};
use crate::updates::{HarnessPlan, ImageUpdates, PlansFn, RefreshFn, UpdateRecord};

mod earlier;
mod installing;
mod settings;

pub const NO_ENGINE: &str = "AI programs run only in Podman on your server, and it isn't ready";
pub const SIGN_IN_AGAIN: &str =
    "AI programs now run only in Podman. Readers who signed in to one before need to sign in again";
pub const VENDOR_WAITING: &str = "Automatic downloads of this program aren't turned on yet";
pub const NOT_PORTED: &str = "This server can't build this program's image yet";

pub type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type ProxyFn = Arc<dyn Fn(String) -> crate::supervisor::BoxFuture<Result<String, Error>> + Send + Sync>;
pub type PlanSource = Arc<dyn Fn(&AgentRuntime, &Env, &Hosting) -> Vec<HarnessPlan> + Send + Sync>;

#[derive(Clone)]
pub struct Hosting {
    pub prepare: ImageFn,
    pub proxy: ProxyFn,
    pub recipes: Arc<Recipes>,
}

impl std::fmt::Debug for Hosting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hosting")
    }
}

impl Hosting {
    pub fn none() -> Self {
        Self {
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            proxy: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            recipes: Arc::new(Recipes::only_bundled()),
        }
    }
}

pub fn schedule(value: Option<&str>) -> Result<&'static str, String> {
    match value.map_or("", str::trim) {
        "" | "daily" => Ok("daily"),
        "manual" => Ok("manual"),
        other => Err(format!("WORDPERCH_AGENT_UPDATES must be daily or manual, not {other}")),
    }
}

pub fn waiting(program: &str, version: &str) -> String {
    match program {
        "codex" => {
            format!(
                "Place OpenAI's archive of the ChatGPT program {version} on your server and set WORDPERCH_CODEX_ARCHIVE to it"
            )
        }
        "opencode" => {
            format!(
                "Place the archive of the OpenRouter program {version} on your server and set WORDPERCH_OPENCODE_ARCHIVE to it"
            )
        }
        _ => VENDOR_WAITING.to_owned(),
    }
}

pub fn waiting_plans(env: &Env, _hosting: &Hosting) -> Vec<HarnessPlan> {
    let set = |name: &str| env(name).is_some_and(|v| !v.trim().is_empty());
    let mut plans = Vec::new();
    for (program, variable) in [
        ("claude", "WORDPERCH_CLAUDE_PROGRAM"),
        ("codex", "WORDPERCH_CODEX_ARCHIVE"),
        ("opencode", "WORDPERCH_OPENCODE_ARCHIVE"),
    ] {
        let Some(document) = recipes::bundled(program) else {
            continue;
        };
        let Some(recipe) = document.harness(AMD64).and_then(|r| r.image_recipe().ok()) else {
            continue;
        };
        let reason = if set(variable) {
            NOT_PORTED.to_owned()
        } else {
            waiting(program, &document.version)
        };
        plans.push(HarnessPlan::waiting(recipe, &reason));
    }
    plans
}

pub fn lazy_image<F, Fut>(build: F) -> ImageFn
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, Error>> + Send + 'static,
{
    let cell: Arc<tokio::sync::Mutex<Option<String>>> = Arc::default();
    let maker = Arc::new(build);
    Arc::new(move || {
        let (cell, maker) = (Arc::clone(&cell), Arc::clone(&maker));
        Box::pin(async move {
            let mut kept = cell.lock().await;
            if let Some(image) = kept.as_ref() {
                return Ok(image.clone());
            }
            let image = maker().await?;
            *kept = Some(image.clone());
            Ok(image)
        })
    })
}

pub enum Images {
    None {
        schedule: &'static str,
    },
    Managed {
        schedule: &'static str,
        updates: Arc<ImageUpdates>,
        images: Arc<RecipeImages>,
        requests: mpsc::UnboundedSender<String>,
    },
}

impl std::fmt::Debug for Images {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentImages")
    }
}

impl Images {
    pub fn manual(runtime: AgentRuntime, state: &Path, plans: PlanSource, env: Env, hosting: Hosting) -> Self {
        let plans = ImagePlans {
            source: plans,
            env,
            hosting,
            shared: true,
        };
        let ledger = Arc::new(FileLedger::new(&state.join("agent-images.json")));
        managed(runtime, ledger, plans, "manual", Arc::new(SystemTime::now))
    }

    pub fn schedule(&self) -> &'static str {
        match self {
            Self::None { schedule } | Self::Managed { schedule, .. } => schedule,
        }
    }

    pub fn last(&self) -> BTreeMap<String, UpdateRecord> {
        match self {
            Self::None { .. } => BTreeMap::new(),
            Self::Managed { updates, .. } => updates.last(),
        }
    }

    pub fn request(&self, program: &str) -> bool {
        match self {
            Self::None { .. } => false,
            Self::Managed { updates, requests, .. } => {
                if !updates.programs().iter().any(|p| p == program) {
                    return false;
                }
                if updates.installs().queue(program) {
                    drop(requests.send(program.to_owned()));
                }
                true
            }
        }
    }

    pub async fn images(&self) -> BTreeMap<String, ProgramImages> {
        match self {
            Self::None { .. } => BTreeMap::new(),
            Self::Managed { updates, .. } => updates.images().await,
        }
    }

    pub async fn rollback(&self, program: &str) -> Result<Option<String>, Error> {
        match self {
            Self::None { .. } => Ok(None),
            Self::Managed { updates, .. } => {
                if !updates.programs().iter().any(|p| p == program) {
                    return Ok(None);
                }
                updates.rollback(program).await.map(Some)
            }
        }
    }

    pub async fn verified(&self, program: &str) -> Result<ImageFacts, Error> {
        let Self::Managed { images, .. } = self else {
            return Err(Error::refused(NO_ENGINE));
        };
        let image = images.verified(program).await?;
        images
            .describe(program)
            .await
            .current
            .and_then(|c| c.facts)
            .filter(|f| f.image == image)
            .ok_or_else(|| {
                Error::refused(format!(
                    "The image of {program} has no build record. Update it from Admin"
                ))
            })
    }
}

pub enum Egress {
    None,
    Supervised {
        supervisor: Arc<EgressSupervisor>,
        plans: EgressPlans,
    },
}

impl std::fmt::Debug for Egress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentEgress")
    }
}

impl Egress {
    pub fn supervised(runtime: AgentRuntime, plans: EgressPlans, image: ImageFn, clock: Clock) -> Self {
        let policy_plans = plans.clone();
        let supervisor = Arc::new(EgressSupervisor::new(
            runtime,
            image,
            Arc::new(move |provider: &str| policy_plans.policy(provider)),
            clock,
        ));
        supervisor.start(Duration::from_secs(30));
        Self::Supervised { supervisor, plans }
    }

    pub async fn close(&self) {
        if let Self::Supervised { supervisor, .. } = self {
            supervisor.close().await;
        }
    }

    pub async fn url(&self, provider: &str) -> Result<String, Error> {
        match self {
            Self::None => Err(Error::refused(discovery::NONE)),
            Self::Supervised { supervisor, .. } => supervisor.url(provider).await,
        }
    }

    pub fn proxy(&self) -> ProxyFn {
        match self {
            Self::None => Arc::new(|_| Box::pin(async { Err(Error::refused(discovery::NONE)) })),
            Self::Supervised { supervisor, .. } => supervised_proxy(Arc::clone(supervisor)),
        }
    }

    pub async fn states(&self) -> Vec<(String, EgressState)> {
        match self {
            Self::None => Vec::new(),
            Self::Supervised { supervisor, plans } => supervisor
                .states(&plans.providers())
                .await
                .into_iter()
                .map(|s| (plans.label(&s.provider), s))
                .collect(),
        }
    }
}

pub struct AgentHost {
    pub runtime: Option<AgentRuntime>,
    pub images: Images,
    pub egress: Egress,
    pub runs: Arc<AgentRuns>,
    pub probe: Probe,
    pub prepare: ImageFn,
    pub engines: Engines,
    pub recipes: Arc<Recipes>,
    sign_ins: Option<SignIns>,
}

impl std::fmt::Debug for AgentHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AgentHost")
    }
}

fn random_key() -> Vec<u8> {
    let mut key = vec![0u8; 32];
    let _ = getrandom::fill(&mut key);
    key
}

impl AgentHost {
    pub async fn system(env: Env, state: &Path, plans: PlanSource, trust: Trust) -> Result<Self, String> {
        let engines = Engines::system(&env, &state.to_string_lossy()).await;
        Self::on(engines, env, state, plans, Recipes::open(state, trust)).await
    }

    pub fn unavailable(engines: Engines, schedule: &'static str, recipes: Arc<Recipes>) -> Self {
        Self {
            runtime: None,
            images: Images::None { schedule },
            egress: Egress::None,
            runs: Arc::new(AgentRuns::default()),
            probe: Probe::new(engines.clone(), harnesses(&recipes)),
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            engines,
            recipes,
            sign_ins: None,
        }
    }

    pub async fn on(
        engines: Engines,
        env: Env,
        state: &Path,
        plans: PlanSource,
        recipes: Recipes,
    ) -> Result<Self, String> {
        let recipes = Arc::new(recipes);
        let open_web = recipes::open_web(env("WORDPERCH_AGENT_OPEN_WEB").as_deref())?;
        let schedule = schedule(env("WORDPERCH_AGENT_UPDATES").as_deref())?;
        let status = engines.answering().await;
        if !matches!(status, EngineStatus::Ready { .. }) {
            return Ok(Self::unavailable(engines, schedule, recipes));
        }
        let installation = Installation::open(state).map_err(|e| e.message().to_owned())?;
        let probe = Probe::new(engines.clone(), harnesses(&recipes)).on_behalf_of(&installation);
        let ledger: Arc<dyn ImageLedger> = Arc::new(FileLedger::new(&state.join("agent-images.json")));
        let runs = Arc::new(AgentRuns::default());
        let clock: Clock = Arc::new(SystemTime::now);
        let sign_ins = SignIns::open(state);
        let key = volume_key(state).map_err(|e| e.message().to_owned())?;
        let runtime = AgentRuntime::new(status.clone(), &key, &installation)
            .map_err(|e| e.0)?
            .limited(limits(&recipes, &ledger));
        match runtime.sweep().await {
            Ok(removed) => tracing::info!(removed, "containers left by this server's last start were removed"),
            Err(error) => tracing::warn!(error = error.message(), "the container sweep failed"),
        }
        let images_runtime = AgentRuntime::new(status.clone(), &random_key(), &installation).map_err(|e| e.0)?;
        let egress_runtime = AgentRuntime::new(status, &random_key(), &installation).map_err(|e| e.0)?;
        let image = bundled_egress_image(&egress_runtime);
        let egress = Egress::supervised(
            egress_runtime,
            egress_plans(&recipes, &ledger, open_web),
            image,
            Arc::clone(&clock),
        );
        let prepare = bundled_prepare_image(&runtime);
        let hosting = Hosting {
            prepare: Arc::clone(&prepare),
            proxy: egress.proxy(),
            recipes: Arc::clone(&recipes),
        };
        let plans = ImagePlans {
            source: plans,
            env,
            hosting,
            shared: false,
        };
        let images = managed(images_runtime, ledger, plans, schedule, clock);
        Ok(Self {
            runtime: Some(runtime),
            images,
            egress,
            runs,
            probe,
            prepare,
            engines,
            recipes,
            sign_ins: Some(sign_ins),
        })
    }

    pub async fn view(&self) -> t::AgentRuntimeStatus {
        let installing = self.images.installing();
        let mut report = self.probe.report(self.images.finished()).await;
        if report.engine.is_some() && self.must_sign_in_again().await {
            report.warning = Some(SIGN_IN_AGAIN.to_owned());
        }
        let engine = report.engine.is_some();
        let parts = ViewParts {
            schedule: self.images.schedule(),
            last: self.images.last(),
            built: if engine {
                self.images.images().await
            } else {
                BTreeMap::new()
            },
            egress: if engine { self.egress.states().await } else { Vec::new() },
            runs: Some(&self.runs),
            installing,
        };
        let mut view = crate::status::view(&report, &parts);
        view.recipes = Some(self.recipes_view());
        view
    }

    async fn must_sign_in_again(&self) -> bool {
        let (Some(sign_ins), Some(runtime)) = (&self.sign_ins, &self.runtime) else {
            return false;
        };
        if sign_ins.kept() {
            return false;
        }
        let found = runtime.has_volumes().await.unwrap_or(true);
        if found {
            sign_ins.keep();
        }
        !found
    }

    pub async fn close(&self) {
        self.egress.close().await;
        self.engines.stop().await;
    }
}

struct SignIns(PathBuf);

impl SignIns {
    fn open(state: &Path) -> Self {
        let first_start = std::fs::symlink_metadata(state.join(VOLUME_KEY)).is_err();
        let sign_ins = Self(state.join("agent-sign-ins-in-podman"));
        if first_start {
            sign_ins.keep();
        }
        sign_ins
    }

    fn kept(&self) -> bool {
        self.0.is_file()
    }

    fn keep(&self) {
        if let Some(state) = self.0.parent() {
            drop(std::fs::create_dir_all(state));
        }
        drop(std::fs::write(&self.0, []));
    }
}

fn supervised_proxy(supervisor: Arc<EgressSupervisor>) -> ProxyFn {
    Arc::new(move |provider: String| {
        let supervisor = Arc::clone(&supervisor);
        Box::pin(async move { supervisor.url(&provider).await })
    })
}

struct ImagePlans {
    source: PlanSource,
    env: Env,
    hosting: Hosting,
    shared: bool,
}

fn running(ledger: &Arc<dyn ImageLedger>, program: &str) -> Option<SignedRecipe> {
    ledger.get(program)?.running()?.signed.clone()
}

fn limits(recipes: &Arc<Recipes>, ledger: &Arc<dyn ImageLedger>) -> LimitsFn {
    let (recipes, ledger) = (Arc::clone(recipes), Arc::clone(ledger));
    Arc::new(move |image: &str| {
        recipes
            .programs()
            .iter()
            .filter_map(|program| ledger.get(&program.id)?.facts.get(image)?.signed.clone())
            .map(|signed| signed.limits)
            .next()
    })
}

fn egress_plans(recipes: &Arc<Recipes>, ledger: &Arc<dyn ImageLedger>, open_web: bool) -> EgressPlans {
    let (recipes, ledger) = (Arc::clone(recipes), Arc::clone(ledger));
    EgressPlans::new(
        Arc::new(move || recipes.declarations(&|program| running(&ledger, program))),
        open_web,
    )
}

fn harnesses(recipes: &Arc<Recipes>) -> HarnessesFn {
    let recipes = Arc::clone(recipes);
    Arc::new(move |platform: &str| recipes::harnesses(&recipes, platform))
}

fn managed(
    runtime: AgentRuntime,
    ledger: Arc<dyn ImageLedger>,
    plans: ImagePlans,
    schedule: &'static str,
    clock: Clock,
) -> Images {
    let ImagePlans {
        source: plans,
        env,
        hosting,
        shared,
    } = plans;
    let trusting = Arc::clone(&hosting.recipes);
    let images = RecipeImages::new(runtime.clone(), ledger, BTreeSet::new())
        .trusting(Arc::new(move |signed| trusting.trusts(signed)));
    let images = Arc::new(if shared { images.sharing_the_engine() } else { images });
    let refreshing = Arc::clone(&hosting.recipes);
    let refresh: RefreshFn = Arc::new(move |program: String| {
        let recipes = Arc::clone(&refreshing);
        Box::pin(async move {
            recipes.refresh(&program, SystemTime::now()).await;
            recipes.tidy().await;
        })
    });
    let plans_runtime = runtime.clone();
    let plans: PlansFn = Arc::new(move || plans(&plans_runtime, &env, &hosting));
    let busy_runtime = runtime;
    let busy: crate::updates::BusyFn = Arc::new(move |program: String| {
        let runtime = busy_runtime.clone();
        Box::pin(async move {
            runtime
                .count(provider_of(&program), Role::Agent)
                .await
                .map_or(true, |n| n > 0)
        })
    });
    let updates = Arc::new(
        ImageUpdates::new(Arc::clone(&images), plans, busy, clock)
            .refreshing(refresh)
            .only_when_allowed(),
    );
    if schedule == "daily" {
        drop(updates.start(Duration::from_secs(120), Duration::from_secs(300)));
    }
    let (requests, mut queue) = mpsc::unbounded_channel::<String>();
    let worker = Arc::downgrade(&updates);
    tokio::spawn(async move {
        while let Some(program) = queue.recv().await {
            let Some(updates) = worker.upgrade() else { return };
            updates.check_queued(&program).await;
        }
    });
    Images::Managed {
        schedule,
        updates,
        images,
        requests,
    }
}

pub fn bundled_egress_image(runtime: &AgentRuntime) -> ImageFn {
    let helper = runtime.clone();
    lazy_image(move || {
        let runtime = helper.clone();
        async move { crate::egress::build_bundled_image(&runtime).await }
    })
}

pub fn bundled_prepare_image(runtime: &AgentRuntime) -> ImageFn {
    let helper = runtime.clone();
    lazy_image(move || {
        let runtime = helper.clone();
        async move { crate::helpers::bundled_prepare_image(&runtime).await }
    })
}
