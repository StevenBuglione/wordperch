use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use tokio::task::JoinHandle;
use wasmtime::component::ResourceTable;
use wasmtime::{Engine, Store, StoreLimitsBuilder, Trap, UpdateDeadline};

use crate::bindings::exports::wordperch::plugin::hooks::{HookFailure, ReaderEvent};
use crate::bindings::exports::wordperch::plugin::metadata::{BookQuery, MetadataCandidate};
use crate::bindings::exports::wordperch::plugin::{assistants, endpoints, views};
use crate::bindings::wordperch::plugin::types;
use crate::bindings::{WordperchPlugin, WordperchPluginPre};
use crate::imports::{Caller, Env, State};
use crate::manifest::FOLDERS;
use wordperch_contract::types::PluginData;
pub use wordperch_plugins_api::running::{CALL_TIMEOUT, CallError, LOOKUP_TIMEOUT, RENDER_TIMEOUT};
use wordperch_plugins_api::types::Contributions;

mod aloud;
mod music;

pub use aloud::Aloud;
pub(crate) use music::PlaysMusic;
pub use music::PluginMusic;

const STOP_TIMEOUT: Duration = Duration::from_secs(1);
const CARRIES_ON_AFTER: Duration = Duration::from_secs(1);
const READINGS: usize = 8;
const LISTENERS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory: usize,
    pub fuel: u64,
    pub instances: usize,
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

struct Live {
    store: Store<State>,
    plugin: WordperchPlugin,
}

type Cell = Arc<tokio::sync::Mutex<Option<Live>>>;

struct Slot {
    cell: Cell,
    used: Instant,
}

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
    stopping: tokio::sync::watch::Sender<bool>,
    nudged: tokio::sync::watch::Sender<()>,
    schedules: Mutex<Vec<JoinHandle<()>>>,
    aloud: Option<ReadsAloud>,
    readings: Arc<tokio::sync::Semaphore>,
    music: Option<PlaysMusic>,
    listeners: Arc<tokio::sync::Semaphore>,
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

fn classify(error: &wasmtime::Error) -> CallError {
    match error.downcast_ref::<Trap>() {
        Some(Trap::Interrupt | Trap::OutOfFuel) => CallError::Timeout,
        _ => CallError::Failed(error.root_cause().to_string()),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ReadsAloud {
    pub(crate) destination: String,
    pub(crate) data: Option<PluginData>,
}

pub(crate) struct Start {
    pub(crate) env: Arc<Env>,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) sha256: String,
    pub(crate) file: String,
    pub(crate) pre: WordperchPluginPre<State>,
    pub(crate) engine: Engine,
    pub(crate) limits: Limits,
    pub(crate) aloud: Option<ReadsAloud>,
    pub(crate) music: Option<PlaysMusic>,
}

impl Running {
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
            aloud,
            music,
        } = start;
        let mut live = new_live(&engine, &pre, &env, &Caller::Plugin, limits).await?;
        arm(&mut live.store, CALL_TIMEOUT, limits.fuel);
        let started = tokio::time::timeout(
            CALL_TIMEOUT,
            live.plugin.wordperch_plugin_plugin().call_start(&mut live.store),
        );
        let contributions = match started.await {
            Ok(Ok(Ok(contributions))) => Contributions::from(contributions),
            Ok(Ok(Err(reason))) => return Err(reason),
            Ok(Err(error)) => return Err(describe(&classify(&error))),
            Err(_) => return Err(describe(&CallError::Timeout)),
        };
        crate::contributions::check(&contributions, &env.granted)?;
        if music.is_some() {
            crate::contributions::apart_from_the_book(&contributions)?;
        }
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
            nudged: tokio::sync::watch::Sender::new(()),
            schedules: Mutex::new(Vec::new()),
            aloud,
            readings: Arc::new(tokio::sync::Semaphore::new(READINGS)),
            music,
            listeners: Arc::new(tokio::sync::Semaphore::new(LISTENERS)),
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

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn granted(&self) -> &BTreeSet<String> {
        &self.env.granted
    }

    pub fn contributions(&self) -> &Contributions {
        &self.contributions
    }

    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    pub fn instances(&self) -> Vec<Caller> {
        let mut callers: Vec<Caller> = lock(&self.pool).keys().cloned().collect();
        callers.sort();
        callers
    }

    pub async fn handle(
        &self,
        caller: &Caller,
        mut request: endpoints::Request,
        limit: Duration,
    ) -> Result<endpoints::Response, CallError> {
        request.caller = types::Caller::from(caller);
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_endpoints().call_handle(store, &request).await
        })
        .await
        .and_then(flatten)
    }

    pub async fn render(
        &self,
        caller: &Caller,
        view: &str,
        mut request: views::ViewRequest,
        limit: Duration,
    ) -> Result<Option<String>, CallError> {
        request.caller = types::Caller::from(caller);
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_views().call_render(store, view, &request).await
        })
        .await
        .and_then(flatten)
    }

    pub async fn act(
        &self,
        caller: &Caller,
        view: &str,
        mut action: views::ViewAction,
        limit: Duration,
    ) -> Result<Option<String>, CallError> {
        action.request.caller = types::Caller::from(caller);
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_views().call_act(store, view, &action).await
        })
        .await
        .and_then(flatten)
    }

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

    pub async fn ready(&self, caller: &Caller, assistant: &str, limit: Duration) -> Result<bool, CallError> {
        self.call(caller, limit, async |store, plugin| {
            plugin.wordperch_plugin_assistants().call_ready(store, assistant).await
        })
        .await
    }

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

    pub async fn tick(&self, name: &str) -> Result<(), CallError> {
        self.call(&Caller::Plugin, CALL_TIMEOUT, async |store, plugin| {
            plugin.wordperch_plugin_schedules().call_tick(store, name).await
        })
        .await
        .and_then(flatten)
    }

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
            if !pool.contains_key(caller)
                && pool.len() >= self.limits.instances
                && let Some(oldest) = pool
                    .iter()
                    .min_by_key(|(_, slot)| (slot.cell.try_lock().is_err(), slot.used))
                    .map(|(key, _)| key.clone())
            {
                (self.env.services.log)(&format!(
                    "plugin {}: {} instances are running; the least recently used one was stopped",
                    self.env.id, self.limits.instances
                ));
                stopped.extend(pool.remove(&oldest));
            }
            let slot = pool.entry(caller.clone()).or_insert_with(|| Slot {
                cell: Arc::new(tokio::sync::Mutex::new(None)),
                used: now,
            });
            slot.used = now;
            Arc::clone(&slot.cell)
        };
        for slot in stopped {
            tokio::spawn(stop(slot.cell));
        }
        cell
    }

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
            let wakes = Wakes {
                stopping: self.stopping.subscribe(),
                nudged: self.nudged.subscribe(),
            };
            handles.push(tokio::spawn(repeat(weak, name, every, wakes)));
        }
    }

    pub(crate) fn nudge(&self) {
        self.nudged.send_replace(());
    }

    fn reads_folders(&self) -> bool {
        self.env.granted.contains(FOLDERS)
    }

    pub(crate) async fn unload(&self) {
        self.closing.store(true, Ordering::Release);
        self.stopping.send_replace(true);
        let schedules: Vec<JoinHandle<()>> = lock(&self.schedules).drain(..).collect();
        for handle in schedules {
            drop(handle.await);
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

struct Wakes {
    stopping: tokio::sync::watch::Receiver<bool>,
    nudged: tokio::sync::watch::Receiver<()>,
}

async fn repeat(weak: Weak<Running>, name: String, every: Duration, mut wakes: Wakes) {
    let at_once = weak.upgrade().is_some_and(|running| running.reads_folders());
    let mut wait = if at_once { Duration::ZERO } else { every };
    loop {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            Ok(()) = wakes.nudged.changed() => {}
            _ = wakes.stopping.wait_for(|stop| *stop) => return,
        }
        wakes.nudged.mark_unchanged();
        wait = every;
        let Some(running) = weak.upgrade() else { return };
        if running.closing() {
            return;
        }
        if let Err(error) = running.tick(&name).await {
            (running.env.services.log)(&format!(
                "plugin {} warning: scheduled task '{name}' failed ({error})",
                running.env.id
            ));
        } else if running.env.unfinished.swap(false, Ordering::AcqRel) {
            wait = every.min(CARRIES_ON_AFTER);
        }
    }
}

async fn stop(cell: Cell) {
    let Ok(mut guard) = cell.try_lock() else { return };
    let Some(mut live) = guard.take() else { return };
    drop(guard);
    arm(&mut live.store, STOP_TIMEOUT, 10_000_000);
    drop(
        tokio::time::timeout(
            STOP_TIMEOUT,
            live.plugin.wordperch_plugin_plugin().call_stop(&mut live.store),
        )
        .await,
    );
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

fn arm(store: &mut Store<State>, limit: Duration, fuel: u64) {
    store.data_mut().deadline = Instant::now() + limit;
    drop(store.set_fuel(fuel));
    store.set_epoch_deadline(1);
}

fn new_store(engine: &Engine, env: &Arc<Env>, caller: &Caller, limits: Limits) -> Store<State> {
    let state = State {
        env: Arc::clone(env),
        caller: caller.clone(),
        limits: StoreLimitsBuilder::new()
            .memory_size(limits.memory)
            .memories(1)
            .tables(16)
            .table_elements(10_000)
            .instances(32)
            .build(),
        deadline: Instant::now() + CALL_TIMEOUT,
        table: ResourceTable::new(),
        open: 0,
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
    store
}

async fn new_live(
    engine: &Engine,
    pre: &WordperchPluginPre<State>,
    env: &Arc<Env>,
    caller: &Caller,
    limits: Limits,
) -> Result<Live, String> {
    let mut store = new_store(engine, env, caller, limits);
    let plugin = tokio::time::timeout(CALL_TIMEOUT, pre.instantiate_async(&mut store))
        .await
        .map_err(|_| describe(&CallError::Timeout))?
        .map_err(|error| describe(&classify(&error)))?;
    Ok(Live { store, plugin })
}
