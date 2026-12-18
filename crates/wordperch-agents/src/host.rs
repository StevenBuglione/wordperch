//! What every agent program on this server runs on (Kotlin `AgentHost`, `AgentImages`, `AgentEgress`, #170, #175,
//! #176, #177): one rootless engine with readers' volumes named by the key in the state folder, the volume helper
//! that ships with the server, the images the update schedule verified and each program's egress proxy.
//! [`AgentHost::runtime`] is `None` when no rootless engine is ready; every program is then refused with
//! [`NO_ENGINE`]. Nothing ever falls back to a host process.
//!
//! The image plans (each program's source, layout and smoke test) come from the providers (S6); until a provider
//! supplies one, its plan waits with the Kotlin server's reason.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::sync::mpsc;
use wordperch_api::types as t;

use crate::Error;
use crate::discovery::{self, EngineStatus};
use crate::images::{FileLedger, ImageFacts, ProgramImages, RecipeImages};
use crate::recipes::{self, EgressPlans};
use crate::runs::AgentRuns;
use crate::runtime::{AgentRuntime, volume_key};
use crate::sandbox::Role;
use crate::status::{Probe, ViewParts};
use crate::supervisor::{Clock, EgressState, EgressSupervisor, ImageFn};
use crate::updates::{HarnessPlan, ImageUpdates, PlansFn, UpdateRecord};

pub const NO_ENGINE: &str = "Claude runs only in a rootless Docker or Podman on your server, and none is ready";
pub const CODEX_WAITING: &str =
    "Place OpenAI's Codex 0.177.4 archive on your server and set WORDPERCH_CODEX_ARCHIVE to it";
pub const OPENCODE_WAITING: &str =
    "Place OpenCode's 2.5.1 archive on your server and set WORDPERCH_OPENCODE_ARCHIVE to it";
/// Why a managed program's vendor download waits (Kotlin `VendorDownload.WAITING`).
pub const VENDOR_WAITING: &str = "Automatic downloads of this program aren't turned on yet";
/// Why a program whose files the owner placed still waits in this build: its layout and qualification are S6's.
pub const NOT_PORTED: &str = "This server can't build this program's image yet";

pub type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// A provider's egress proxy address, started when first asked for.
pub type ProxyFn = Arc<dyn Fn(String) -> crate::supervisor::BoxFuture<Result<String, Error>> + Send + Sync>;
/// The plans for one runtime: each program's recipe, source, layout and smoke test.
pub type PlanSource = Arc<dyn Fn(&AgentRuntime, &Env, &Hosting) -> Vec<HarnessPlan> + Send + Sync>;

/// What a program's smoke test may use besides the runtime (Kotlin's `prepare` and `proxy` closures in
/// `AgentImages.builtInPlans`): the volume helper image and each provider's egress proxy.
#[derive(Clone)]
pub struct Hosting {
    pub prepare: ImageFn,
    pub proxy: ProxyFn,
}

impl std::fmt::Debug for Hosting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hosting")
    }
}

impl Hosting {
    /// Nothing available: every step is refused with [`NO_ENGINE`].
    pub fn none() -> Self {
        Self {
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
            proxy: Arc::new(|_| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
        }
    }
}

/// The update schedule the operator chose, `WORDPERCH_AGENT_UPDATES=daily|manual`. Anything else is refused.
pub fn schedule(value: Option<&str>) -> Result<&'static str, String> {
    match value.map_or("", str::trim) {
        "" | "daily" => Ok("daily"),
        "manual" => Ok("manual"),
        other => Err(format!("WORDPERCH_AGENT_UPDATES must be daily or manual, not {other}")),
    }
}

/// The built-in plans as they stand without the providers' layouts: each waits with its reason.
pub fn waiting_plans(env: &Env, _hosting: &Hosting) -> Vec<HarnessPlan> {
    let set = |name: &str| env(name).is_some_and(|v| !v.trim().is_empty());
    let mut plans = Vec::new();
    for (declaration, variable, unset) in [
        (recipes::claude(), "WORDPERCH_CLAUDE_PROGRAM", VENDOR_WAITING),
        (recipes::codex(), "WORDPERCH_CODEX_ARCHIVE", CODEX_WAITING),
        (recipes::open_code(), "WORDPERCH_OPENCODE_ARCHIVE", OPENCODE_WAITING),
    ] {
        let Some(recipe) = declaration.recipe.and_then(|r| r.image_recipe().ok()) else {
            continue;
        };
        plans.push(HarnessPlan::waiting(
            recipe,
            if set(variable) { NOT_PORTED } else { unset },
        ));
    }
    plans
}

/// Builds an image once, the first time it is needed; a failure is retried at the next use.
pub fn lazy_image<F, Fut>(build: F) -> ImageFn
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<String, Error>> + Send + 'static,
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

/// The agent images and their update schedule (Kotlin `AgentImages`). `None` has no engine or no recipes.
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
    /// Updated only when asked, with the ledger in `state` and `plans` for the images (Kotlin `AgentImages.system`
    /// with `WORDPERCH_AGENT_UPDATES=manual`, as `wordperch agents check` makes them).
    pub fn manual(runtime: AgentRuntime, state: &Path, plans: PlanSource, env: Env, hosting: Hosting) -> Self {
        managed(runtime, state, plans, env, "manual", hosting, Arc::new(SystemTime::now))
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

    /// The owner's manual update: queued, so the request returns at once. False when no recipe has that id.
    pub fn request(&self, program: &str) -> bool {
        match self {
            Self::None { .. } => false,
            Self::Managed { updates, requests, .. } => {
                if !updates.programs().iter().any(|p| p == program) {
                    return false;
                }
                let _ = requests.send(program.to_owned());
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

    /// The owner's rollback: `Ok(None)` when no recipe has that id, a refusal when there is nothing to go back to.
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

    /// What `program`'s current image was built from, checked just before use.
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

/// The server's egress proxies (Kotlin `AgentEgress`).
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
    /// The proxies for `plans`' providers on `runtime`, from `image`, health-checked every 30 seconds (Kotlin
    /// `AgentEgress.Supervised`).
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

    /// Stops the health checks and every proxy.
    pub async fn close(&self) {
        if let Self::Supervised { supervisor, .. } = self {
            supervisor.close().await;
        }
    }

    /// The proxy address for `provider`'s agents.
    pub async fn url(&self, provider: &str) -> Result<String, Error> {
        match self {
            Self::None => Err(Error::refused(discovery::NONE)),
            Self::Supervised { supervisor, .. } => supervisor.url(provider).await,
        }
    }

    /// The proxy addresses as a function, for programs' smoke tests.
    pub fn proxy(&self) -> ProxyFn {
        match self {
            Self::None => Arc::new(|_| Box::pin(async { Err(Error::refused(discovery::NONE)) })),
            Self::Supervised { supervisor, .. } => {
                let supervisor = Arc::clone(supervisor);
                Arc::new(move |provider: String| {
                    let supervisor = Arc::clone(&supervisor);
                    Box::pin(async move { supervisor.url(&provider).await })
                })
            }
        }
    }

    /// Each provider's proxy, with its label, for the owner.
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

/// The agent host: the runtime (when a rootless engine is ready), images, proxies, runs and the owner's probe.
pub struct AgentHost {
    pub runtime: Option<AgentRuntime>,
    pub images: Images,
    pub egress: Egress,
    pub runs: Arc<AgentRuns>,
    pub probe: Probe,
    /// The volume helper image, built once when a program first needs it.
    pub prepare: ImageFn,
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
    /// The server's own: the rootless engine at its standard place (`env` is read only to find this user's
    /// folders), the key and ledger in `state`, and `plans` for the images. Call inside a Tokio runtime: the update
    /// schedule and the proxies' health checks start here. A mistyped setting stops it here, as in Kotlin.
    pub async fn system(env: Env, state: &Path, plans: PlanSource) -> Result<Self, String> {
        Self::open(env, state, plans, false).await
    }

    /// As [`AgentHost::system`], but first removes every container an earlier start left on the engine
    /// ([`AgentRuntime::sweep`]), before any update or proxy starts. Only for the front door's start, before the Kotlin
    /// child starts and only when that child runs no agents (`intelligence-runs`, S9). With no rootless engine it does
    /// nothing; a sweep that fails is logged and the host starts anyway.
    pub async fn system_swept(env: Env, state: &Path, plans: PlanSource) -> Result<Self, String> {
        Self::open(env, state, plans, true).await
    }

    /// The host with no runtime, images or proxies, reporting `schedule`: what Kotlin has while it runs no agents
    /// (`intelligence-runs`), so what the owner sees when the server's own host can't be built. The owner's probe
    /// still looks for an engine.
    pub fn unavailable(env: Env, schedule: &'static str) -> Self {
        Self {
            runtime: None,
            images: Images::None { schedule },
            egress: Egress::None,
            runs: Arc::new(AgentRuns::default()),
            probe: Probe::new(env, recipes::harnesses()),
            prepare: Arc::new(|| Box::pin(async { Err(Error::refused(NO_ENGINE)) })),
        }
    }

    async fn open(env: Env, state: &Path, plans: PlanSource, sweep: bool) -> Result<Self, String> {
        let open_web = recipes::open_web(env("WORDPERCH_AGENT_OPEN_WEB").as_deref())?;
        let schedule = schedule(env("WORDPERCH_AGENT_UPDATES").as_deref())?;
        let places = discovery::standard(&*env);
        let status = discovery::detect(&places, false, discovery::current_uid()).await;
        if !matches!(status, EngineStatus::Ready { .. }) {
            return Ok(Self::unavailable(env, schedule));
        }
        let probe = Probe::new(Arc::clone(&env), recipes::harnesses());
        let runs = Arc::new(AgentRuns::default());
        let clock: Clock = Arc::new(SystemTime::now);
        let key = volume_key(state).map_err(|e| e.message().to_owned())?;
        let runtime = AgentRuntime::new(status.clone(), &key).map_err(|e| e.0)?;
        if sweep {
            match runtime.sweep().await {
                Ok(removed) => tracing::info!(removed, "containers left by the last start were removed"),
                Err(error) => tracing::warn!(error = error.message(), "the container sweep failed"),
            }
        }
        // Only smoke-test volumes and the proxy are named with these keys; readers' volumes use the server's own.
        let images_runtime = AgentRuntime::new(status.clone(), &random_key()).map_err(|e| e.0)?;
        let egress_runtime = AgentRuntime::new(status, &random_key()).map_err(|e| e.0)?;
        let image = bundled_egress_image(&egress_runtime);
        let egress = Egress::supervised(
            egress_runtime,
            EgressPlans::built_in(open_web),
            image,
            Arc::clone(&clock),
        );
        let prepare = bundled_prepare_image(&runtime);
        let hosting = Hosting {
            prepare: Arc::clone(&prepare),
            proxy: egress.proxy(),
        };
        let images = managed(images_runtime, state, plans, env, schedule, hosting, clock);
        Ok(Self {
            runtime: Some(runtime),
            images,
            egress,
            runs,
            probe,
            prepare,
        })
    }

    /// The owner's view of the runtime (`GET /api/v2/admin/agent-runtime`).
    pub async fn view(&self) -> t::AgentRuntimeStatus {
        let report = self.probe.report().await;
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
        };
        crate::status::view(&report, &parts)
    }
}

fn managed(
    runtime: AgentRuntime,
    state: &Path,
    plans: PlanSource,
    env: Env,
    schedule: &'static str,
    hosting: Hosting,
    clock: Clock,
) -> Images {
    let ledger = Arc::new(FileLedger::new(&state.join("agent-images.json")));
    let images = Arc::new(RecipeImages::new(runtime.clone(), ledger, BTreeSet::new()));
    let plans_runtime = runtime.clone();
    let plans: PlansFn = Arc::new(move || plans(&plans_runtime, &env, &hosting));
    let busy_runtime = runtime;
    let busy: crate::updates::BusyFn = Arc::new(move |program: String| {
        let runtime = busy_runtime.clone();
        Box::pin(async move { runtime.count(&program, Role::Agent).await.map_or(true, |n| n > 0) })
    });
    let updates = Arc::new(ImageUpdates::new(Arc::clone(&images), plans, busy, clock));
    if schedule == "daily" {
        drop(updates.start(Duration::from_secs(120), Duration::from_secs(300)));
    }
    let (requests, mut queue) = mpsc::unbounded_channel::<String>();
    let worker = Arc::downgrade(&updates);
    tokio::spawn(async move {
        while let Some(program) = queue.recv().await {
            let Some(updates) = worker.upgrade() else { return };
            let _ = updates.check_now(&program).await;
        }
    });
    Images::Managed {
        schedule,
        updates,
        images,
        requests,
    }
}

/// The proxy image built from the helper that ships with the server, once, when a proxy first needs it.
pub fn bundled_egress_image(runtime: &AgentRuntime) -> ImageFn {
    let helper = runtime.clone();
    lazy_image(move || {
        let runtime = helper.clone();
        async move { crate::egress::build_bundled_image(&runtime).await }
    })
}

/// The volume helper image built from the helper that ships with the server, once, when a program first needs it.
pub fn bundled_prepare_image(runtime: &AgentRuntime) -> ImageFn {
    let helper = runtime.clone();
    lazy_image(move || {
        let runtime = helper.clone();
        async move { crate::helpers::bundled_prepare_image(&runtime).await }
    })
}
