use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use tokio::task::JoinHandle;
use wasmtime::Engine;
use wasmtime::component::{HasSelf, Linker};
use wordperch_contract::types::{PluginInfo, PluginStatus};
use wordperch_core::language::Language;
use wordperch_plugins_api::words;
use wordperch_store::StoreError;

use crate::bindings::backup_storage::wordperch::plugin::storage_service;
use crate::bindings::folders::wordperch::plugin as kept;
use crate::bindings::{WordperchPlugin, WordperchPluginPre};
use crate::imports::{Env, Services, State};
use crate::manifest::{READING_ALOUD, network_host};
use crate::moved::Moved;
use crate::reviewed::{self, Developer};
use crate::running::{Limits, PlaysMusic, ReadsAloud, Running, Start};
use crate::service::Access;
use crate::state::{self, Record};
use files::{Kind, files, kind, modified};
use package::{Approved, InvalidPlugin, Package, SPEECH_TIMES};
pub(crate) use status::data;
use status::{Seen, Standing, file_of, info, unreadable};
pub use versions::NOTHING_BEFORE;

mod files;
mod folders;
mod harnesses;
mod held;
mod manage;
pub mod package;
mod providers;
pub(crate) mod registry;
mod sources;
mod status;
mod storages;
mod versions;
mod voices;

pub const SETTLE: Duration = Duration::from_millis(750);
pub const POLL: Duration = Duration::from_secs(2);
fn built_for_java(language: Language) -> &'static str {
    language.pick(
        "Built for the Java plugin system. Install its WebAssembly version.",
        "Hecho para el sistema de complementos de Java. Instala su versión de WebAssembly.",
    )
}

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

    #[must_use]
    pub fn for_tests(mut self) -> Self {
        self.loopback_http = true;
        self.test_imports = true;
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("no such plugin")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Package(#[from] InvalidPlugin),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the plugins folder: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
enum Entry {
    Valid { file: String, package: Box<Package> },
    Invalid { file: String, problem: String },
    Java { file: String, id: String },
}

impl Entry {
    fn package(&self) -> Option<&Package> {
        match self {
            Self::Valid { package, .. } => Some(package),
            Self::Invalid { .. } | Self::Java { .. } => None,
        }
    }
}

#[derive(Default)]
struct Shared {
    known: Vec<Entry>,
    loaded: BTreeMap<String, Arc<Running>>,
    failures: HashMap<String, (String, String)>,
    compiled: HashMap<String, Package>,
    unsettled: bool,
    vouched: Option<String>,
    held: held::Held,
}

struct Inner {
    directory: PathBuf,
    incoming: PathBuf,
    engine: Engine,
    harnesses: tokio::sync::Mutex<HashMap<String, Arc<wordperch_harness_api::Loaded>>>,
    linker: Linker<State>,
    services: Services,
    options: Options,
    shared: Mutex<Shared>,
    changes: tokio::sync::Mutex<()>,
    generation: tokio::sync::watch::Sender<u64>,
    films: tokio::sync::watch::Sender<u64>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    shelf: OnceLock<HashMap<String, Called>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Called {
    pub name: String,
    pub summary: String,
}

#[derive(Clone)]
pub struct Host(Arc<Inner>);

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("directory", &self.0.directory)
            .finish_non_exhaustive()
    }
}

fn destination(service: Option<&Access>, record: &Record) -> String {
    let mut hosts: Vec<String> = service.map(Access::host).into_iter().collect();
    hosts.extend(record.granted.iter().filter_map(|p| network_host(p)).map(str::to_owned));
    hosts.join(", ")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn linker(engine: &Engine, test_imports: bool) -> wasmtime::Result<Linker<State>> {
    let mut linker = Linker::new(engine);
    WordperchPlugin::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    crate::bindings::aloud::wordperch::plugin::service::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    crate::bindings::music::wordperch::plugin::media::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    kept::records::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    kept::folders::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    kept::audio_files::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    storage_service::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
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

impl Host {
    pub fn new(directory: impl Into<PathBuf>, services: Services, options: Options) -> Result<Self, HostError> {
        let directory = directory.into();
        let incoming = directory.join(".incoming");
        std::fs::create_dir_all(&incoming)?;
        let engine = crate::engine::ticking().map_err(|error| HostError::Invalid(error.to_string()))?;
        let linker = linker(&engine, options.test_imports).map_err(|error| HostError::Invalid(error.to_string()))?;
        Ok(Self(Arc::new(Inner {
            directory,
            incoming,
            engine,
            harnesses: tokio::sync::Mutex::default(),
            linker,
            services,
            options,
            shared: Mutex::new(Shared::default()),
            changes: tokio::sync::Mutex::new(()),
            generation: tokio::sync::watch::channel(0).0,
            films: tokio::sync::watch::channel(0).0,
            tasks: Mutex::new(Vec::new()),
            shelf: OnceLock::new(),
        })))
    }

    pub fn directory(&self) -> &Path {
        &self.0.directory
    }

    pub(crate) fn call_as_on_the_shelf(&self, called: HashMap<String, Called>) {
        drop(self.0.shelf.set(called));
    }

    fn called(&self, id: &str) -> Option<&Called> {
        self.0.shelf.get()?.get(id)
    }

    fn name_of(&self, manifest: &crate::manifest::Manifest) -> String {
        self.called(&manifest.id)
            .map_or_else(|| manifest.name.clone(), |called| called.name.clone())
    }

    pub fn allows_loopback_http(&self) -> bool {
        self.0.options.loopback_http
    }

    pub fn developer(&self) -> Result<Developer, StoreError> {
        reviewed::developer(&self.0.services.store)
    }

    pub(crate) fn standing(&self) -> Result<Standing, StoreError> {
        Ok(Standing {
            developer: self.developer()?.on,
            blocks: crate::blocks::Blocks::of(&self.0.services.store)?,
        })
    }

    pub(crate) fn manifest_of(&self, id: &str) -> Option<crate::manifest::Manifest> {
        self.valid(id).map(|(_, package)| package.manifest)
    }

    pub async fn set_developer(&self, on: bool) -> Result<(), HostError> {
        let _changing = self.0.changes.lock().await;
        reviewed::set_developer(&self.0.services.store, on)?;
        self.reconcile_locked().await
    }

    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.0.generation.subscribe()
    }

    pub(crate) fn films(&self) -> tokio::sync::watch::Receiver<u64> {
        self.0.films.subscribe()
    }

    pub async fn inspect(&self, bytes: Arc<[u8]>) -> Result<Package, InvalidPlugin> {
        let engine = self.0.engine.clone();
        let testing = self.0.options.test_imports;
        tokio::task::spawn_blocking(move || package::read(&engine, &bytes, testing))
            .await
            .unwrap_or_else(|_| Err(InvalidPlugin("The plugin could not be read.".into())))
    }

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
                let running = lock(&self.0.shared)
                    .loaded
                    .values()
                    .find(|running| running.file() == file)
                    .map(|running| running.id().to_owned());
                seen.extend(running);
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
            Box::pin(self.settle_one(&id, file, &package)).await?;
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
        shared.held.drop_all();
        shared.unsettled = unsettled;
        drop(shared);
        self.0.generation.send_modify(|generation| *generation += 1);
        Ok(())
    }

    async fn settle_one(&self, id: &str, file: &str, package: &Package) -> Result<(), HostError> {
        let record = state::record(&self.0.services.store, id)?;
        let approved = Approved::of(package.clone(), record, &self.standing()?).ok();
        let current = lock(&self.0.shared).loaded.get(id).cloned();
        if let Some(current) = current
            && (approved.is_none() || current.sha256() != package.sha256)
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
        if package.pinned() || package.manifest.voice.is_some() {
            return Ok(());
        }
        if let (Some(approved), false, false) = (approved, loaded, failed) {
            self.load(file, &approved).await;
        }
        Ok(())
    }

    async fn load(&self, file: &str, approved: &Approved) {
        let (package, manifest, record) = (approved.package(), approved.manifest(), approved.record());
        let service = manifest
            .service
            .as_ref()
            .map(|spec| Access::new(spec, record))
            .transpose();
        let prepared = self
            .0
            .linker
            .instantiate_pre(approved.component())
            .and_then(WordperchPluginPre::new)
            .map_err(|error| format!("{error:#}").lines().next().unwrap_or("").to_owned());
        let prepared = prepared.and_then(|pre| Ok((pre, service?, self.source(approved)?)));
        let started = match prepared {
            Ok((pre, service, facts)) => {
                let aloud = manifest.provides(READING_ALOUD).then(|| ReadsAloud {
                    destination: destination(service.as_ref(), record),
                    data: data(manifest),
                    tells_times: package::exports(&self.0.engine, approved.component(), SPEECH_TIMES),
                });
                let music = manifest.music.clone().map(|spec| PlaysMusic {
                    spec,
                    destination: destination(service.as_ref(), record),
                    data: data(manifest),
                });
                let env = Arc::new(Env {
                    id: manifest.id.clone(),
                    granted: record.granted.clone(),
                    services: self.0.services.clone(),
                    loopback_http: self.0.options.loopback_http,
                    service,
                    room: crate::records::Room::default(),
                    unfinished: AtomicBool::new(false),
                    films: manifest.video.is_some().then(|| Moved::new(self.0.films.clone())),
                    withheld: sources::withheld(manifest),
                });
                Running::start(Start {
                    env,
                    name: self.name_of(manifest),
                    version: manifest.version.clone(),
                    sha256: package.sha256.clone(),
                    file: file.to_owned(),
                    pre,
                    engine: self.0.engine.clone(),
                    limits: self.0.options.limits,
                    aloud,
                    music,
                    video: manifest.video.clone(),
                    facts,
                })
                .await
            }
            Err(reason) => Err(reason),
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

    pub fn list(&self) -> Result<Vec<PluginInfo>, HostError> {
        self.list_in(Language::English)
    }

    pub fn list_in(&self, language: Language) -> Result<Vec<PluginInfo>, HostError> {
        let (known, loaded, failures) = {
            let shared = lock(&self.0.shared);
            let loaded: HashMap<String, String> = shared
                .loaded
                .iter()
                .map(|(id, running)| (id.clone(), running.sha256().to_owned()))
                .collect();
            (shared.known.clone(), loaded, shared.failures.clone())
        };
        let standing = self.standing()?;
        known
            .iter()
            .map(|entry| match entry {
                Entry::Invalid { file, problem } => Ok(unreadable(
                    file,
                    file,
                    PluginStatus::Invalid,
                    &words::said(problem, language),
                )),
                Entry::Java { file, id } => Ok(unreadable(id, file, PluginStatus::Failed, built_for_java(language))),
                Entry::Valid { file, package } => {
                    let record = state::record(&self.0.services.store, &package.manifest.id)?;
                    let mut info = info(
                        file,
                        package,
                        record.as_ref(),
                        &Seen {
                            loaded: &loaded,
                            failures: &failures,
                            standing: &standing,
                        },
                        language,
                    );
                    if let Some(called) = self.called(&info.id) {
                        info.name.clone_from(&called.name);
                        info.description.clone_from(&called.summary);
                    }
                    Ok(info)
                }
            })
            .collect()
    }

    pub fn info(&self, id: &str) -> Result<Option<PluginInfo>, HostError> {
        self.info_in(id, Language::English)
    }

    pub fn info_in(&self, id: &str, language: Language) -> Result<Option<PluginInfo>, HostError> {
        Ok(self.list_in(language)?.into_iter().find(|info| info.id == id))
    }

    pub fn running(&self) -> Vec<Arc<Running>> {
        lock(&self.0.shared)
            .loaded
            .values()
            .filter(|running| !running.closing())
            .cloned()
            .collect()
    }

    pub fn plugin(&self, id: &str) -> Option<Arc<Running>> {
        lock(&self.0.shared)
            .loaded
            .get(id)
            .filter(|running| !running.closing())
            .cloned()
    }

    pub fn granted(&self, id: &str) -> BTreeSet<String> {
        self.plugin(id)
            .map_or_else(BTreeSet::new, |running| running.granted().clone())
    }

    fn valid(&self, id: &str) -> Option<(String, Package)> {
        lock(&self.0.shared).known.iter().find_map(|entry| match entry {
            Entry::Valid { file, package } if package.manifest.id == id => Some((file.clone(), (**package).clone())),
            Entry::Valid { .. } | Entry::Invalid { .. } | Entry::Java { .. } => None,
        })
    }

    pub fn watch(&self) {
        let host = self.clone();
        let poll = self.0.options.poll;
        let handle = tokio::spawn(async move {
            let mut fingerprint = String::new();
            loop {
                host.scan(&mut fingerprint).await;
                tokio::time::sleep(poll).await;
            }
        });
        lock(&self.0.tasks).push(handle);
    }

    async fn scan(&self, fingerprint: &mut String) {
        let now = files::fingerprint(&self.0.directory);
        if now != *fingerprint || lock(&self.0.shared).unsettled {
            match self.reconcile().await {
                Ok(_) => *fingerprint = now,
                Err(error) => (self.0.services.log)(&format!("plugin directory scan failed: {error}")),
            }
        }
        for running in self.running() {
            running.sweep();
        }
    }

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
