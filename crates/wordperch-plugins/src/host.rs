//! The plugin host: installs, starts, upgrades and stops plugins while the server runs (Kotlin's `PluginHost`).
//!
//! The plugins folder is the source of truth for what is installed: a `<id>.wasm` copied in is picked up, one replaced
//! is upgraded, one removed is stopped. The admin operations write the same folder. [`Host::reconcile`] brings the
//! running set in line with the folder and the owner's decisions in `plugin_installation`; [`Host::watch`] calls it
//! when the folder changes (a 2 s poll; a file must be unchanged for 750 ms before it is read). A JVM plugin left in
//! the folder (`*.jar`) is listed as failed and never opened, unless a WebAssembly plugin has taken its id.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use tokio::task::JoinHandle;
use wasmtime::Engine;
use wasmtime::component::{HasSelf, Linker};
use wordperch_api::types::{PluginInfo, PluginStatus, SettingInfo, SettingSpec as WireSpec, SettingType as WireType};
use wordperch_store::StoreError;

use crate::bindings::{WordperchPlugin, WordperchPluginPre};
use crate::imports::{Env, Services, State};
use crate::manifest::{Manifest, SettingType, length};
use crate::package::{self, InvalidPlugin, Package};
use crate::running::{Limits, Running, Start};
use crate::state::{self, Record};

mod registry;

/// A file must be unchanged this long before it is read, so a copy in progress is not.
pub const SETTLE: Duration = Duration::from_millis(750);
/// How often [`Host::watch`] looks at the folder.
pub const POLL: Duration = Duration::from_secs(2);
/// What a JVM plugin left in the folder is listed with (D3).
pub const JAVA_PROBLEM: &str = "Built for the Java plugin system. Install its WebAssembly version.";

/// How the host runs plugins.
#[derive(Debug, Clone)]
pub struct Options {
    pub limits: Limits,
    pub poll: Duration,
    pub settle: Duration,
    loopback_http: bool,
    test_imports: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            poll: POLL,
            settle: SETTLE,
            loopback_http: false,
            test_imports: false,
        }
    }
}

impl Options {
    /// The defaults, with each instance's memory from `WORDPERCH_PLUGIN_MEMORY_MB` (default 16, at most 256).
    pub fn from_env() -> Self {
        let megabytes = std::env::var("WORDPERCH_PLUGIN_MEMORY_MB")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|mb| (1..=256).contains(mb))
            .unwrap_or(16);
        let mut options = Self::default();
        options.limits.memory = megabytes << 20;
        options
    }

    /// For the server's own tests only, and reachable from no setting: plugins may use plain http to 127.0.0.1 and
    /// localhost (to reach a stand-in), and the test fixtures may import `wordperch:plugin/testing`.
    #[must_use]
    pub fn for_tests(mut self) -> Self {
        self.loopback_http = true;
        self.test_imports = true;
        self
    }
}

/// Why an owner's operation was refused.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// No installed plugin has that id. The routes answer 404 `plugin_not_found`.
    #[error("no such plugin")]
    NotFound,
    /// The request breaks a rule. The routes answer 422 `invalid_plugin_request` with this text.
    #[error("{0}")]
    Invalid(String),
    /// The file is not a plugin this host can run. The routes answer 422 `invalid_plugin` with this text.
    #[error(transparent)]
    Package(#[from] InvalidPlugin),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the plugins folder: {0}")]
    Io(#[from] std::io::Error),
}

/// One file in the folder, as the last pass read it.
#[derive(Debug, Clone)]
enum Entry {
    Valid { file: String, package: Box<Package> },
    Invalid { file: String, problem: String },
    Java { file: String, id: String },
}

#[derive(Default)]
struct Shared {
    known: Vec<Entry>,
    loaded: BTreeMap<String, Arc<Running>>,
    /// The digest that failed and why, by id.
    failures: HashMap<String, (String, String)>,
    /// Compiled packages by digest, so a pass doesn't compile an unchanged file again.
    compiled: HashMap<String, Package>,
    unsettled: bool,
}

struct Inner {
    directory: PathBuf,
    incoming: PathBuf,
    engine: Engine,
    linker: Linker<State>,
    services: Services,
    options: Options,
    shared: Mutex<Shared>,
    /// Held by every operation that changes the running set, so they run one at a time.
    changes: tokio::sync::Mutex<()>,
    generation: tokio::sync::watch::Sender<u64>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// The plugin host. Cheap to clone.
#[derive(Clone)]
pub struct Host(Arc<Inner>);

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("directory", &self.0.directory)
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The linker every plugin's instances use: all imports, each checking its grant, plus `testing.sleep` for tests.
fn linker(engine: &Engine, test_imports: bool) -> wasmtime::Result<Linker<State>> {
    let mut linker = Linker::new(engine);
    WordperchPlugin::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    if test_imports {
        linker
            .instance(package::TESTING)?
            .func_wrap_async("sleep", |_store, (millis,): (u32,)| {
                Box::new(async move {
                    tokio::time::sleep(Duration::from_millis(u64::from(millis))).await;
                    Ok(())
                })
            })?;
    }
    Ok(linker)
}

/// Advances the engine's epoch every 10 ms for as long as the engine lives.
fn tick(engine: &Engine) {
    let weak = engine.weak();
    std::thread::Builder::new()
        .name("plugin-epoch".into())
        .spawn(move || {
            while let Some(engine) = weak.upgrade() {
                engine.increment_epoch();
                drop(engine);
                std::thread::sleep(Duration::from_millis(10));
            }
        })
        .ok();
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Wasm,
    Jar,
}

/// Whether a file in the folder is a package (`*.wasm`) or a JVM plugin (`*.jar`), as Kotlin's globs match them.
fn kind(name: &str) -> Option<Kind> {
    match Path::new(name).extension().and_then(std::ffi::OsStr::to_str) {
        Some("wasm") => Some(Kind::Wasm),
        Some("jar") => Some(Kind::Jar),
        _ => None,
    }
}

/// The folder's plugin files, by name.
fn files(directory: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind(&name).is_some() && entry.file_type()?.is_file() {
            out.push((name, entry.path()));
        }
    }
    out.sort();
    Ok(out)
}

impl Host {
    /// A host for the plugins in `directory`, which it creates with its `.incoming` folder. Nothing runs until
    /// [`reconcile`](Self::reconcile).
    pub fn new(directory: impl Into<PathBuf>, services: Services, options: Options) -> Result<Self, HostError> {
        let directory = directory.into();
        let incoming = directory.join(".incoming");
        std::fs::create_dir_all(&incoming)?;
        let engine = crate::engine::engine().map_err(|error| HostError::Invalid(error.to_string()))?;
        let linker = linker(&engine, options.test_imports).map_err(|error| HostError::Invalid(error.to_string()))?;
        tick(&engine);
        Ok(Self(Arc::new(Inner {
            directory,
            incoming,
            engine,
            linker,
            services,
            options,
            shared: Mutex::new(Shared::default()),
            changes: tokio::sync::Mutex::new(()),
            generation: tokio::sync::watch::channel(0).0,
            tasks: Mutex::new(Vec::new()),
        })))
    }

    /// The plugins folder.
    pub fn directory(&self) -> &Path {
        &self.0.directory
    }

    /// Whether tests may reach stand-ins over loopback http. Never in production.
    pub fn allows_loopback_http(&self) -> bool {
        self.0.options.loopback_http
    }

    /// Counts passes that may have changed the running set, for example to refresh provider lists.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.0.generation.subscribe()
    }

    /// Reads a package and checks it without installing it: what a registry install does before it trusts the bytes.
    pub async fn inspect(&self, bytes: Arc<[u8]>) -> Result<Package, InvalidPlugin> {
        let engine = self.0.engine.clone();
        let testing = self.0.options.test_imports;
        tokio::task::spawn_blocking(move || package::read(&engine, &bytes, testing))
            .await
            .unwrap_or_else(|_| Err(InvalidPlugin("The plugin could not be read.".into())))
    }

    /// Brings the running plugins in line with the folder and the owner's decisions.
    pub async fn reconcile(&self) -> Result<Vec<PluginInfo>, HostError> {
        let _changing = self.0.changes.lock().await;
        self.reconcile_locked().await?;
        self.list()
    }

    async fn reconcile_locked(&self) -> Result<(), HostError> {
        let files = files(&self.0.directory)?;
        let now = SystemTime::now();
        let settle = self.0.options.settle;
        let mut known: Vec<Entry> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut unsettled = false;
        let mut digests = BTreeSet::new();
        for (file, path) in files.iter().filter(|(name, _)| kind(name) == Some(Kind::Wasm)) {
            let fresh = modified(path).is_some_and(|at| now.duration_since(at).unwrap_or_default() < settle);
            if fresh {
                unsettled = true;
                if let Some(running) = lock(&self.0.shared)
                    .loaded
                    .values()
                    .find(|running| running.file() == file)
                {
                    seen.insert(running.id().to_owned());
                }
                continue;
            }
            let bytes: Arc<[u8]> = std::fs::read(path)?.into();
            let digest = package::sha256(&bytes);
            let cached = lock(&self.0.shared).compiled.get(&digest).cloned();
            let package = match cached {
                Some(package) => package,
                None => match self.inspect(bytes).await {
                    Ok(package) => package,
                    Err(InvalidPlugin(problem)) => {
                        known.push(Entry::Invalid {
                            file: file.clone(),
                            problem,
                        });
                        continue;
                    }
                },
            };
            digests.insert(digest.clone());
            lock(&self.0.shared).compiled.insert(digest, package.clone());
            let id = package.manifest.id.clone();
            if !seen.insert(id.clone()) {
                known.push(Entry::Invalid {
                    file: file.clone(),
                    problem: format!("Another file already provides '{id}'."),
                });
                continue;
            }
            known.push(Entry::Valid {
                file: file.clone(),
                package: Box::new(package.clone()),
            });
            self.settle_one(&id, file, &package).await?;
        }
        for (file, _) in files.iter().filter(|(name, _)| kind(name) == Some(Kind::Jar)) {
            let id = file.trim_end_matches(".jar").to_owned();
            if !seen.contains(&id) {
                known.push(Entry::Java { file: file.clone(), id });
            }
        }
        known.sort_by(|a, b| file_of(a).cmp(file_of(b)));
        let gone: Vec<Arc<Running>> = {
            let mut shared = lock(&self.0.shared);
            let ids: Vec<String> = shared.loaded.keys().filter(|id| !seen.contains(*id)).cloned().collect();
            ids.iter().filter_map(|id| shared.loaded.remove(id)).collect()
        };
        for running in gone {
            self.unload(&running).await;
        }
        let mut shared = lock(&self.0.shared);
        shared.failures.retain(|id, _| seen.contains(id));
        shared.compiled.retain(|digest, _| digests.contains(digest));
        shared.known = known;
        shared.unsettled = unsettled;
        drop(shared);
        self.0.generation.send_modify(|generation| *generation += 1);
        Ok(())
    }

    /// Starts, stops or upgrades one valid plugin so it matches its file and the owner's decisions.
    async fn settle_one(&self, id: &str, file: &str, package: &Package) -> Result<(), HostError> {
        let record = state::record(&self.0.services.store, id)?;
        let wanted = blocker(&package.manifest, record.as_ref()).is_none();
        let current = lock(&self.0.shared).loaded.get(id).cloned();
        if let Some(current) = current
            && (!wanted || current.sha256() != package.sha256)
        {
            lock(&self.0.shared).loaded.remove(id);
            self.unload(&current).await;
        }
        let (loaded, failed) = {
            let shared = lock(&self.0.shared);
            let failed = shared
                .failures
                .get(id)
                .is_some_and(|(digest, _)| *digest == package.sha256);
            (shared.loaded.contains_key(id), failed)
        };
        if let (true, false, false, Some(record)) = (wanted, loaded, failed, record) {
            self.load(file, package, record).await;
        }
        Ok(())
    }

    async fn load(&self, file: &str, package: &Package, record: Record) {
        let manifest = &package.manifest;
        let started = match self
            .0
            .linker
            .instantiate_pre(&package.component)
            .and_then(WordperchPluginPre::new)
        {
            Ok(pre) => {
                let env = Arc::new(Env {
                    id: manifest.id.clone(),
                    granted: record.granted,
                    services: self.0.services.clone(),
                    loopback_http: self.0.options.loopback_http,
                });
                Running::start(Start {
                    env,
                    name: manifest.name.clone(),
                    version: manifest.version.clone(),
                    sha256: package.sha256.clone(),
                    file: file.to_owned(),
                    pre,
                    engine: self.0.engine.clone(),
                    limits: self.0.options.limits,
                })
                .await
            }
            Err(error) => Err(format!("{error:#}").lines().next().unwrap_or("").to_owned()),
        };
        let log = &self.0.services.log;
        match started {
            Ok(running) => {
                let count = crate::contributions::count(running.contributions());
                log(&format!(
                    "plugin {} {} started with {count} extension(s)",
                    manifest.id, manifest.version
                ));
                let mut shared = lock(&self.0.shared);
                shared.failures.remove(&manifest.id);
                shared.loaded.insert(manifest.id.clone(), running);
            }
            Err(reason) => {
                log(&format!(
                    "plugin {} {} failed to start: {reason}",
                    manifest.id, manifest.version
                ));
                let problem: String = format!("Could not start: {reason}").chars().take(500).collect();
                lock(&self.0.shared)
                    .failures
                    .insert(manifest.id.clone(), (package.sha256.clone(), problem));
            }
        }
    }

    async fn unload(&self, running: &Running) {
        running.unload().await;
        (self.0.services.log)(&format!("plugin {} {} unloaded", running.id(), running.version()));
    }

    /// Every plugin in the folder, running or not, with what it needs before it can run.
    pub fn list(&self) -> Result<Vec<PluginInfo>, HostError> {
        let (known, loaded, failures) = {
            let shared = lock(&self.0.shared);
            let loaded: HashMap<String, String> = shared
                .loaded
                .iter()
                .map(|(id, running)| (id.clone(), running.sha256().to_owned()))
                .collect();
            (shared.known.clone(), loaded, shared.failures.clone())
        };
        known
            .iter()
            .map(|entry| match entry {
                Entry::Invalid { file, problem } => Ok(unreadable(file, file, PluginStatus::Invalid, problem)),
                Entry::Java { file, id } => Ok(unreadable(id, file, PluginStatus::Failed, JAVA_PROBLEM)),
                Entry::Valid { file, package } => {
                    let record = state::record(&self.0.services.store, &package.manifest.id)?;
                    Ok(info(file, package, record.as_ref(), &loaded, &failures))
                }
            })
            .collect()
    }

    /// One plugin as [`list`](Self::list) shows it.
    pub fn info(&self, id: &str) -> Result<Option<PluginInfo>, HostError> {
        Ok(self.list()?.into_iter().find(|info| info.id == id))
    }

    /// The running plugins, in id order.
    pub fn running(&self) -> Vec<Arc<Running>> {
        lock(&self.0.shared)
            .loaded
            .values()
            .filter(|running| !running.closing())
            .cloned()
            .collect()
    }

    /// The running plugin `id`.
    pub fn plugin(&self, id: &str) -> Option<Arc<Running>> {
        lock(&self.0.shared)
            .loaded
            .get(id)
            .filter(|running| !running.closing())
            .cloned()
    }

    /// The permissions a running plugin runs with; empty when it isn't running.
    pub fn granted(&self, id: &str) -> BTreeSet<String> {
        self.plugin(id)
            .map_or_else(BTreeSet::new, |running| running.granted().clone())
    }

    fn valid(&self, id: &str) -> Option<(String, Package)> {
        lock(&self.0.shared).known.iter().find_map(|entry| match entry {
            Entry::Valid { file, package } if package.manifest.id == id => Some((file.clone(), (**package).clone())),
            _ => None,
        })
    }

    /// Checks `bytes` and places them in the folder as `<id>.wasm`, replacing any other file of the same id. The
    /// owner still approves it before it runs, unless its permissions were already granted.
    pub async fn install(&self, bytes: Arc<[u8]>) -> Result<PluginInfo, HostError> {
        if bytes.len() > package::MAX_BYTES {
            return Err(InvalidPlugin("The plugin is larger than 64 MiB.".into()).into());
        }
        let package = self.inspect(bytes.clone()).await?;
        let id = package.manifest.id.clone();
        let _changing = self.0.changes.lock().await;
        let temp = self.0.incoming.join(format!("upload-{}.wasm", &package.sha256[..16]));
        std::fs::write(&temp, &bytes)?;
        let target = self.0.directory.join(format!("{id}.wasm"));
        let others: Vec<String> = lock(&self.0.shared)
            .known
            .iter()
            .filter_map(|entry| match entry {
                Entry::Valid { file, package } if package.manifest.id == id => Some(file.clone()),
                _ => None,
            })
            .collect();
        for other in others {
            let path = self.0.directory.join(other);
            if path != target {
                let _ = std::fs::remove_file(path);
            }
        }
        let placed = std::fs::rename(&temp, &target).and_then(|()| {
            // The upload is complete, so it need not wait for the settle time.
            let file = std::fs::File::options().write(true).open(&target)?;
            file.set_modified(SystemTime::now() - self.0.options.settle)
        });
        if let Err(error) = placed {
            let _ = std::fs::remove_file(&temp);
            return Err(error.into());
        }
        lock(&self.0.shared).compiled.insert(package.sha256.clone(), package);
        self.reconcile_locked().await?;
        self.info(&id)?
            .ok_or_else(|| HostError::Invalid("The plugin disappeared during installation.".into()))
    }

    /// Stops and removes a plugin, or a JVM plugin left in the folder. Its settings and storage go too unless
    /// `keep_data`. `false` when there is no such plugin.
    pub async fn uninstall(&self, id: &str, keep_data: bool) -> Result<bool, HostError> {
        let _changing = self.0.changes.lock().await;
        let file = lock(&self.0.shared).known.iter().find_map(|entry| match entry {
            Entry::Valid { file, package } if package.manifest.id == id => Some(file.clone()),
            Entry::Java { file, id: java } if java == id => Some(file.clone()),
            _ => None,
        });
        let Some(file) = file else { return Ok(false) };
        match std::fs::remove_file(self.0.directory.join(file)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.reconcile_locked().await?;
        if !keep_data {
            state::delete(&self.0.services.store, id)?;
        }
        Ok(true)
    }

    /// Grants exactly the permissions the installed version asks for, and turns the plugin on.
    pub async fn approve(&self, id: &str, permissions: &[String]) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        let (_, package) = self.valid(id).ok_or(HostError::NotFound)?;
        let requested: BTreeSet<String> = package.manifest.permissions.iter().cloned().collect();
        if permissions.iter().cloned().collect::<BTreeSet<_>>() != requested {
            return Err(HostError::Invalid(
                "Approve the exact permissions the plugin requests.".into(),
            ));
        }
        let store = &self.0.services.store;
        let settings = state::record(store, id)?.map_or_else(Vec::new, |record| record.settings);
        state::save(
            store,
            &Record {
                id: id.to_owned(),
                enabled: true,
                granted: requested,
                settings,
            },
        )?;
        lock(&self.0.shared).failures.remove(id);
        self.settled(id).await
    }

    /// Turns a plugin on or off.
    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        self.valid(id).ok_or(HostError::NotFound)?;
        let store = &self.0.services.store;
        let record = state::record(store, id)?.unwrap_or_else(|| Record::new(id));
        state::save(store, &Record { enabled, ..record })?;
        if enabled {
            lock(&self.0.shared).failures.remove(id);
        }
        self.settled(id).await
    }

    /// Saves setting values, in order. An empty value clears a setting. A running plugin reads them live.
    pub async fn configure(&self, id: &str, values: &[(String, String)]) -> Result<PluginInfo, HostError> {
        let _changing = self.0.changes.lock().await;
        let (_, package) = self.valid(id).ok_or(HostError::NotFound)?;
        for (key, value) in values {
            let spec = package
                .manifest
                .setting(key)
                .ok_or_else(|| HostError::Invalid(format!("Unknown setting '{key}'.")))?;
            if length(value) > 4000 {
                return Err(HostError::Invalid(
                    "Setting values are limited to 4000 characters.".into(),
                ));
            }
            if spec.kind == SettingType::Boolean && !["", "true", "false"].contains(&value.as_str()) {
                return Err(HostError::Invalid(format!("'{key}' is true or false.")));
            }
        }
        let store = &self.0.services.store;
        let mut record = state::record(store, id)?.unwrap_or_else(|| Record::new(id));
        for (key, value) in values {
            match record.settings.iter_mut().find(|(saved, _)| saved == key) {
                Some((_, saved)) => saved.clone_from(value),
                None => record.settings.push((key.clone(), value.clone())),
            }
        }
        record.settings.retain(|(_, value)| !value.is_empty());
        state::save(store, &record)?;
        lock(&self.0.shared).failures.remove(id);
        self.settled(id).await
    }

    async fn settled(&self, id: &str) -> Result<PluginInfo, HostError> {
        self.reconcile_locked().await?;
        self.info(id)?.ok_or(HostError::NotFound)
    }

    /// Watches the folder, so a copied, replaced or deleted package takes effect within seconds, and stops instances
    /// left idle. Runs until [`close`](Self::close).
    pub fn watch(&self) {
        let host = self.clone();
        let poll = self.0.options.poll;
        let handle = tokio::spawn(async move {
            let mut fingerprint = String::new();
            loop {
                let now = host.fingerprint();
                if now != fingerprint || lock(&host.0.shared).unsettled {
                    match host.reconcile().await {
                        Ok(_) => fingerprint = now,
                        Err(error) => (host.0.services.log)(&format!("plugin directory scan failed: {error}")),
                    }
                }
                for running in host.running() {
                    running.sweep();
                }
                tokio::time::sleep(poll).await;
            }
        });
        lock(&self.0.tasks).push(handle);
    }

    fn fingerprint(&self) -> String {
        let Ok(files) = files(&self.0.directory) else {
            return String::new();
        };
        files
            .iter()
            .map(|(name, path)| {
                let meta = std::fs::metadata(path).ok();
                let size = meta.as_ref().map_or(0, std::fs::Metadata::len);
                let at = meta.and_then(|meta| meta.modified().ok());
                format!("{name}:{size}:{at:?}")
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    /// Stops watching and stops every plugin.
    pub async fn close(&self) {
        for handle in lock(&self.0.tasks).drain(..) {
            handle.abort();
        }
        let _changing = self.0.changes.lock().await;
        let running: Vec<Arc<Running>> = std::mem::take(&mut lock(&self.0.shared).loaded).into_values().collect();
        for plugin in running {
            self.unload(&plugin).await;
        }
    }
}

fn file_of(entry: &Entry) -> &str {
    match entry {
        Entry::Valid { file, .. } | Entry::Invalid { file, .. } | Entry::Java { file, .. } => file,
    }
}

/// Why a plugin should not run now, or `None` when it should.
fn blocker(manifest: &Manifest, record: Option<&Record>) -> Option<PluginStatus> {
    let Some(record) = record else {
        return Some(PluginStatus::AwaitingApproval);
    };
    if !manifest
        .permissions
        .iter()
        .all(|permission| record.granted.contains(permission))
    {
        return Some(PluginStatus::AwaitingApproval);
    }
    if !record.enabled {
        return Some(PluginStatus::Disabled);
    }
    if !missing_settings(manifest, Some(record)).is_empty() {
        return Some(PluginStatus::NeedsSettings);
    }
    None
}

fn missing_settings(manifest: &Manifest, record: Option<&Record>) -> Vec<String> {
    manifest
        .settings
        .iter()
        .filter(|spec| {
            spec.required
                && record
                    .and_then(|record| record.setting(&spec.key))
                    .is_none_or(str::is_empty)
        })
        .map(|spec| spec.key.clone())
        .collect()
}

/// An entry the host couldn't read as a plugin.
fn unreadable(id: &str, file: &str, status: PluginStatus, problem: &str) -> PluginInfo {
    PluginInfo {
        id: id.to_owned(),
        name: file.to_owned(),
        version: String::new(),
        description: String::new(),
        author: String::new(),
        status,
        problem: Some(problem.to_owned()),
        file: file.to_owned(),
        sha256: None,
        permissions: Some(Vec::new()),
        granted: Some(Vec::new()),
        settings: Some(Vec::new()),
    }
}

fn info(
    file: &str,
    package: &Package,
    record: Option<&Record>,
    loaded: &HashMap<String, String>,
    failures: &HashMap<String, (String, String)>,
) -> PluginInfo {
    let manifest = &package.manifest;
    let failure = failures
        .get(&manifest.id)
        .filter(|(digest, _)| *digest == package.sha256)
        .map(|(_, problem)| problem.clone());
    let status = if loaded.get(&manifest.id) == Some(&package.sha256) {
        PluginStatus::Active
    } else if failure.is_some() {
        PluginStatus::Failed
    } else {
        blocker(manifest, record).unwrap_or(PluginStatus::Failed)
    };
    let missing = missing_settings(manifest, record);
    let problem = failure.or_else(|| (!missing.is_empty()).then(|| format!("Set {} first.", missing.join(", "))));
    let settings = manifest
        .settings
        .iter()
        .map(|spec| {
            let value = record.and_then(|record| record.setting(&spec.key));
            SettingInfo {
                spec: WireSpec {
                    key: spec.key.clone(),
                    label: spec.label.clone(),
                    r#type: Some(match spec.kind {
                        SettingType::Text => WireType::Text,
                        SettingType::Secret => WireType::Secret,
                        SettingType::Boolean => WireType::Boolean,
                    }),
                    required: Some(spec.required),
                    help: Some(spec.help.clone()),
                },
                is_set: value.is_some_and(|value| !value.is_empty()),
                value: value.filter(|_| spec.kind != SettingType::Secret).map(str::to_owned),
            }
        })
        .collect();
    PluginInfo {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.clone(),
        status,
        problem,
        file: file.to_owned(),
        sha256: Some(package.sha256.clone()),
        permissions: Some(manifest.permissions.clone()),
        granted: Some(record.map_or_else(Vec::new, |record| record.granted.iter().cloned().collect())),
        settings: Some(settings),
    }
}
