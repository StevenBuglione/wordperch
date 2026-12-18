//! A running plugin: its compiled component, its contributions and its instances, one per caller.
//!
//! Instances come from one `InstancePre` per plugin version. Each (plugin, [`Caller`]) pair gets its own, made on its
//! first call and started with `start`. At most [`Limits::instances`] live per plugin; past that the least recently
//! used one is stopped, and any left idle for [`Limits::idle`] is stopped too. Calls to one instance run one at a time.
//!
//! Every call runs under three limits: a deadline (the epoch ticks every 10 ms; past the deadline the guest traps,
//! and the whole call, host imports included, is also under a tokio timeout of the same length, since a guest blocked
//! in an import never reaches an epoch check, R7), fuel (a CPU cap a host sleep doesn't spend) and memory. A call
//! that traps, runs out of time or fuel, or is cancelled drops its instance, and the caller's next call starts a
//! fresh one; other callers' instances are untouched. An upgrade starts a new [`Running`]: calls already holding the
//! old one finish on the old code.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use tokio::task::JoinHandle;
use wasmtime::{Engine, Store, StoreLimitsBuilder, Trap, UpdateDeadline};

use crate::bindings::exports::wordperch::plugin::hooks::{HookFailure, ReaderEvent};
use crate::bindings::exports::wordperch::plugin::metadata::{BookQuery, MetadataCandidate};
use crate::bindings::exports::wordperch::plugin::plugin::Contributions;
use crate::bindings::exports::wordperch::plugin::{assistants, endpoints, views};
use crate::bindings::{WordperchPlugin, WordperchPluginPre};
use crate::imports::{Caller, Env, State};

/// Kotlin's `CALL_TIMEOUT`: endpoints, view actions, hook deliveries, schedules.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Kotlin's `RENDER_TIMEOUT`, for each view.
pub const RENDER_TIMEOUT: Duration = Duration::from_secs(5);
/// Kotlin's `LOOKUP_TIMEOUT`, for each metadata source.
pub const LOOKUP_TIMEOUT: Duration = Duration::from_secs(15);
/// How long `stop` may take when the host drops an instance.
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

/// The limits each instance runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of linear memory per instance.
    pub memory: usize,
    /// Fuel per call: the CPU cap. 10^10, about half a second of a tight loop on the workstation (`timings` in
    /// `tests/limits.rs` measured 10^8 in 5 ms), well past what any real call needs and far below the deadline.
    pub fuel: u64,
    /// Live instances per plugin.
    pub instances: usize,
    /// An instance idle this long is stopped.
    pub idle: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory: 16 << 20,
            fuel: 10_000_000_000,
            instances: 32,
            idle: Duration::from_secs(600),
        }
    }
}

/// Why a call into a plugin got no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallError {
    /// The plugin is stopping or was removed: treat it as gone.
    #[error("the plugin is not running")]
    Unavailable,
    /// The call ran past its deadline or its fuel. The routes answer 504 `plugin_timeout`.
    #[error("the plugin took too long")]
    Timeout,
    /// The plugin trapped, could not start, or returned an error. The routes answer 502 `plugin_failed`; the text is
    /// for the log.
    #[error("the plugin failed: {0}")]
    Failed(String),
}

/// A live instance and its store.
struct Live {
    store: Store<State>,
    plugin: WordperchPlugin,
}

type Cell = Arc<tokio::sync::Mutex<Option<Live>>>;

struct Slot {
    cell: Cell,
    used: Instant,
}

/// A running plugin.
pub struct Running {
    pub(crate) env: Arc<Env>,
    name: String,
    version: String,
    sha256: String,
    file: String,
    contributions: Contributions,
    pre: WordperchPluginPre<State>,
    engine: Engine,
    limits: Limits,
    pool: Mutex<HashMap<Caller, Slot>>,
    closing: AtomicBool,
    /// Wakes the schedules out of their wait when the plugin stops.
    stopping: tokio::sync::watch::Sender<bool>,
    schedules: Mutex<Vec<JoinHandle<()>>>,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running")
            .field("id", &self.env.id)
            .field("version", &self.version)
            .field("instances", &lock(&self.pool).len())
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a failed wasmtime call means for the caller.
fn classify(error: &wasmtime::Error) -> CallError {
    match error.downcast_ref::<Trap>() {
        Some(Trap::Interrupt | Trap::OutOfFuel) => CallError::Timeout,
        // The root cause: a trap's own description, or what a host import refused, without wasmtime's backtrace.
        _ => CallError::Failed(error.root_cause().to_string()),
    }
}

/// The arguments [`Running::start`] needs.
pub(crate) struct Start {
    pub(crate) env: Arc<Env>,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) sha256: String,
    pub(crate) file: String,
    pub(crate) pre: WordperchPluginPre<State>,
    pub(crate) engine: Engine,
    pub(crate) limits: Limits,
}

impl Running {
    /// Makes the plugin's own instance, starts it, checks its contributions and starts its schedules. An error is the
    /// problem shown after "Could not start: ".
    pub(crate) async fn start(start: Start) -> Result<Arc<Self>, String> {
        let Start {
            env,
            name,
            version,
            sha256,
            file,
            pre,
            engine,
            limits,
        } = start;
        let mut live = new_live(&engine, &pre, &env, &Caller::Plugin, limits).await?;
        arm(&mut live.store, CALL_TIMEOUT, limits.fuel);
        let started = tokio::time::timeout(
            CALL_TIMEOUT,
            live.plugin.wordperch_plugin_plugin().call_start(&mut live.store),
        );
        let contributions = match started.await {
            Ok(Ok(Ok(contributions))) => contributions,
            Ok(Ok(Err(reason))) => return Err(reason),
            Ok(Err(error)) => return Err(describe(&classify(&error))),
            Err(_) => return Err(describe(&CallError::Timeout)),
        };
        crate::contributions::check(&contributions, &env.granted)?;
        let running = Arc::new(Self {
            env,
            name,
            version,
            sha256,
            file,
            contributions,
            pre,
            engine,
            limits,
            pool: Mutex::new(HashMap::new()),
            closing: AtomicBool::new(false),
            stopping: tokio::sync::watch::Sender::new(false),
            schedules: Mutex::new(Vec::new()),
        });
        let cell = Arc::new(tokio::sync::Mutex::new(Some(live)));
        lock(&running.pool).insert(
            Caller::Plugin,
            Slot {
                cell,
                used: Instant::now(),
            },
        );
        running.schedule();
        Ok(running)
    }

    pub fn id(&self) -> &str {
        &self.env.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// The package's digest.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// The package's file name in the plugins folder.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The permissions it runs with: those granted when it started.
    pub fn granted(&self) -> &BTreeSet<String> {
        &self.env.granted
    }

    /// What `start` contributed, checked.
    pub fn contributions(&self) -> &Contributions {
        &self.contributions
    }

    /// Whether it is being stopped: new calls get [`CallError::Unavailable`].
    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    /// The callers with a live instance, for tests and the log.
    pub fn instances(&self) -> Vec<Caller> {
        let mut callers: Vec<Caller> = lock(&self.pool).keys().cloned().collect();
        callers.sort();
        callers
    }

    /// Calls `endpoint` for `caller`. The request's caller is set from `caller`.
    pub async fn handle(
        &self,
        caller: &Caller,
        mut request: endpoints::Request,
        limit: Duration,
    ) -> Result<endpoints::Response, CallError> {
        request.caller = caller.wit();
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_endpoints().call_handle(store, &request).await
        })
        .await
        .and_then(flatten)
    }

    /// Renders `view` for `caller`: its `ViewNode` JSON, or `None` to show nothing.
    pub async fn render(
        &self,
        caller: &Caller,
        view: &str,
        mut request: views::ViewRequest,
        limit: Duration,
    ) -> Result<Option<String>, CallError> {
        request.caller = caller.wit();
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_views().call_render(store, view, &request).await
        })
        .await
        .and_then(flatten)
    }

    /// Runs one of `view`'s actions for `caller` and returns its tree as it is now.
    pub async fn act(
        &self,
        caller: &Caller,
        view: &str,
        mut action: views::ViewAction,
        limit: Duration,
    ) -> Result<Option<String>, CallError> {
        action.request.caller = caller.wit();
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_views().call_act(store, view, &action).await
        })
        .await
        .and_then(flatten)
    }

    /// Delivers a reader's event to `hook`. The inner error is the plugin's own [`HookFailure`].
    pub async fn deliver(
        &self,
        caller: &Caller,
        hook: &str,
        event: &ReaderEvent,
        limit: Duration,
    ) -> Result<Result<(), HookFailure>, CallError> {
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_hooks().call_deliver(store, hook, event).await
        })
        .await
    }

    /// Asks metadata source `source`, on the plugin's own instance.
    pub async fn lookup(
        &self,
        source: &str,
        query: &BookQuery,
        limit: Duration,
    ) -> Result<Vec<MetadataCandidate>, CallError> {
        self.call(&Caller::Plugin, limit, async |store, plugin| {
            plugin
                .wordperch_plugin_metadata()
                .call_lookup(store, source, query)
                .await
        })
        .await
        .and_then(flatten)
    }

    /// Whether reading assistant `assistant` can answer now.
    pub async fn ready(&self, caller: &Caller, assistant: &str, limit: Duration) -> Result<bool, CallError> {
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_assistants().call_ready(store, assistant).await
        })
        .await
    }

    /// A study question about `passage` from reading assistant `assistant`.
    pub async fn study_question(
        &self,
        caller: &Caller,
        assistant: &str,
        passage: &assistants::Passage,
        limit: Duration,
    ) -> Result<assistants::Question, CallError> {
        self.call(caller, limit, async |store, plugin| {
            plugin
                .wordperch_plugin_assistants()
                .call_study_question(store, assistant, passage)
                .await
        })
        .await
        .and_then(flatten)
    }

    /// A summary of `passage` in `language` from reading assistant `assistant`.
    pub async fn chapter_summary(
        &self,
        caller: &Caller,
        assistant: &str,
        passage: &assistants::Passage,
        language: &str,
        limit: Duration,
    ) -> Result<assistants::Summary, CallError> {
        self.call(caller, limit, async |store, plugin| {
            plugin
                .wordperch_plugin_assistants()
                .call_chapter_summary(store, assistant, passage, language)
                .await
        })
        .await
        .and_then(flatten)
    }

    /// Runs schedule `name` once, on the plugin's own instance.
    pub async fn tick(&self, name: &str) -> Result<(), CallError> {
        self.call(&Caller::Plugin, CALL_TIMEOUT, async |store, plugin| {
            plugin.wordperch_plugin_schedules().call_tick(store, name).await
        })
        .await
        .and_then(flatten)
    }

    /// Runs `call` on `caller`'s instance, making and starting one if it has none, under `limit` and the fuel cap.
    async fn call<R>(
        &self,
        caller: &Caller,
        limit: Duration,
        call: impl AsyncFnOnce(&mut Store<State>, &WordperchPlugin) -> wasmtime::Result<R>,
    ) -> Result<R, CallError> {
        if self.closing() {
            return Err(CallError::Unavailable);
        }
        let slot = self.checkout(caller);
        let deadline = Instant::now() + limit;
        let outcome = tokio::time::timeout(limit, async {
            let mut guard = slot.lock().await;
            // Taken out while it runs: if this future is dropped or the call fails, the instance goes with it.
            let mut live = match guard.take() {
                Some(live) => live,
                None => self.fresh(caller, deadline).await?,
            };
            arm(
                &mut live.store,
                deadline.saturating_duration_since(Instant::now()),
                self.limits.fuel,
            );
            let answer = call(&mut live.store, &live.plugin)
                .await
                .map_err(|error| classify(&error))?;
            *guard = Some(live);
            Ok(answer)
        });
        outcome.await.unwrap_or(Err(CallError::Timeout))
    }

    /// A new instance for `caller`, started.
    async fn fresh(&self, caller: &Caller, deadline: Instant) -> Result<Live, CallError> {
        let mut live = new_live(&self.engine, &self.pre, &self.env, caller, self.limits)
            .await
            .map_err(CallError::Failed)?;
        arm(
            &mut live.store,
            deadline.saturating_duration_since(Instant::now()),
            self.limits.fuel,
        );
        match live.plugin.wordperch_plugin_plugin().call_start(&mut live.store).await {
            Ok(Ok(_)) => Ok(live),
            Ok(Err(reason)) => Err(CallError::Failed(format!("Could not start: {reason}"))),
            Err(error) => Err(classify(&error)),
        }
    }

    /// `caller`'s slot, made if it has none; evicts idle and surplus instances.
    fn checkout(&self, caller: &Caller) -> Cell {
        let now = Instant::now();
        let mut stopped = Vec::new();
        let cell = {
            let mut pool = lock(&self.pool);
            let idle: Vec<Caller> = pool
                .iter()
                .filter(|(key, slot)| *key != caller && now.duration_since(slot.used) >= self.limits.idle)
                .map(|(key, _)| key.clone())
                .collect();
            stopped.extend(idle.iter().filter_map(|key| pool.remove(key)));
            if !pool.contains_key(caller) && pool.len() >= self.limits.instances {
                let oldest = pool
                    .iter()
                    .min_by_key(|(_, slot)| (slot.cell.try_lock().is_err(), slot.used))
                    .map(|(key, _)| key.clone());
                if let Some(oldest) = oldest {
                    (self.env.services.log)(&format!(
                        "plugin {}: {} instances are running; the least recently used one was stopped",
                        self.env.id, self.limits.instances
                    ));
                    stopped.extend(pool.remove(&oldest));
                }
            }
            let slot = pool.entry(caller.clone()).or_insert_with(|| Slot {
                cell: Arc::new(tokio::sync::Mutex::new(None)),
                used: now,
            });
            slot.used = now;
            slot.cell.clone()
        };
        for slot in stopped {
            tokio::spawn(stop(slot.cell));
        }
        cell
    }

    /// Stops idle instances past [`Limits::idle`]: the host calls this periodically.
    pub(crate) fn sweep(&self) {
        let now = Instant::now();
        let stale: Vec<Slot> = {
            let mut pool = lock(&self.pool);
            let keys: Vec<Caller> = pool
                .iter()
                .filter(|(_, slot)| now.duration_since(slot.used) >= self.limits.idle && slot.cell.try_lock().is_ok())
                .map(|(key, _)| key.clone())
                .collect();
            keys.iter().filter_map(|key| pool.remove(key)).collect()
        };
        for slot in stale {
            tokio::spawn(stop(slot.cell));
        }
    }

    fn schedule(self: &Arc<Self>) {
        let mut handles = lock(&self.schedules);
        for schedule in &self.contributions.schedules {
            let every = Duration::from_secs(u64::from(schedule.every_seconds));
            let name = schedule.name.clone();
            let weak: Weak<Self> = Arc::downgrade(self);
            let mut stopping = self.stopping.subscribe();
            handles.push(tokio::spawn(async move {
                loop {
                    // Only the wait is cut short: a tick already running finishes, so stopping never leaves a write behind.
                    tokio::select! {
                        () = tokio::time::sleep(every) => {}
                        _ = stopping.wait_for(|stop| *stop) => return,
                    }
                    let Some(running) = weak.upgrade() else { return };
                    if running.closing() {
                        return;
                    }
                    if let Err(error) = running.tick(&name).await {
                        (running.env.services.log)(&format!(
                            "plugin {} warning: scheduled task '{name}' failed ({error})",
                            running.env.id
                        ));
                    }
                }
            }));
        }
    }

    /// Stops taking calls, ends the schedules and stops idle instances. Calls in progress finish, and a tick in
    /// progress finishes before this returns, so nothing the plugin runs writes after it is turned off.
    pub(crate) async fn unload(&self) {
        self.closing.store(true, Ordering::Release);
        self.stopping.send_replace(true);
        let schedules: Vec<JoinHandle<()>> = lock(&self.schedules).drain(..).collect();
        for handle in schedules {
            let _ = handle.await;
        }
        let slots: Vec<Slot> = lock(&self.pool).drain().map(|(_, slot)| slot).collect();
        for slot in slots {
            stop(slot.cell).await;
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        for handle in lock(&self.schedules).drain(..) {
            handle.abort();
        }
    }
}

/// Calls `stop` on an idle instance, briefly, and drops it. A busy one is left to finish and dropped after.
async fn stop(cell: Cell) {
    let Ok(mut guard) = cell.try_lock() else { return };
    let Some(mut live) = guard.take() else { return };
    drop(guard);
    arm(&mut live.store, STOP_TIMEOUT, 10_000_000);
    let _ = tokio::time::timeout(
        STOP_TIMEOUT,
        live.plugin.wordperch_plugin_plugin().call_stop(&mut live.store),
    )
    .await;
}

fn flatten<T>(result: Result<T, String>) -> Result<T, CallError> {
    result.map_err(CallError::Failed)
}

fn describe(error: &CallError) -> String {
    match error {
        CallError::Timeout => "it took too long".into(),
        CallError::Unavailable => "it was stopped".into(),
        CallError::Failed(reason) => reason.clone(),
    }
}

/// Gives the next call `limit` and `fuel`.
fn arm(store: &mut Store<State>, limit: Duration, fuel: u64) {
    store.data_mut().deadline = Instant::now() + limit;
    // Fuel is on in the engine's settings, so setting it can't fail.
    let _ = store.set_fuel(fuel);
    store.set_epoch_deadline(1);
}

/// A new store and instance for `caller`, not yet started.
async fn new_live(
    engine: &Engine,
    pre: &WordperchPluginPre<State>,
    env: &Arc<Env>,
    caller: &Caller,
    limits: Limits,
) -> Result<Live, String> {
    let state = State {
        env: env.clone(),
        caller: caller.clone(),
        limits: StoreLimitsBuilder::new()
            .memory_size(limits.memory)
            .memories(1)
            .tables(16)
            .table_elements(10_000)
            .instances(32)
            .build(),
        deadline: Instant::now() + CALL_TIMEOUT,
    };
    let mut store = Store::new(engine, state);
    store.limiter(|state| &mut state.limits);
    store.epoch_deadline_callback(|context| {
        Ok(if Instant::now() >= context.data().deadline {
            UpdateDeadline::Interrupt
        } else {
            UpdateDeadline::Yield(1)
        })
    });
    arm(&mut store, CALL_TIMEOUT, limits.fuel);
    let plugin = tokio::time::timeout(CALL_TIMEOUT, pre.instantiate_async(&mut store))
        .await
        .map_err(|_| describe(&CallError::Timeout))?
        .map_err(|error| describe(&classify(&error)))?;
    Ok(Live { store, plugin })
}
