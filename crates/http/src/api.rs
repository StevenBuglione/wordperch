#![expect(
    clippy::result_large_err,
    reason = "a handler hands an unclaimed request back to the fallback router by value; boxing it would allocate on every pass"
)]

mod access;
mod account;
mod account_changes;
mod activity;
mod adding;
mod address;
mod admin_access;
mod agent_access;
mod agents;
mod ai;
mod ai_accounts;
mod ai_settings;
mod ai_turns;
mod alerts;
pub use alerts::checkup;
mod annotations;
mod ask;
mod assistant;
mod audiobooks;
mod automations;
mod backups;
mod book;
mod books;
mod browse;
mod catalog;
mod catalog_sync;
mod catch_up;
mod changes;
mod chapter_names;
mod chapter_question;
mod compress;
mod copies;
mod cover_checks;
mod covers;
mod detail;
mod diagnostics;
pub(crate) use diagnostics::watched;
mod display;
mod edition;
mod export;
mod failure;
mod fallback;
mod filling;
mod glance;
mod helpers;
mod home;
mod installation_key;
mod jobs;
mod key_limit;
mod keys;
mod later;
mod library_setup;
mod library_start;
mod limit;
mod listeners;
mod local;
pub(crate) use fallback::{Respelled, decoded as decoded_segment};
mod lists;
mod marketplace;
pub use marketplace::{copies_stop_with_a_restore, parts_in_a_backup};
mod mcp;
mod metadata;
mod music;
mod new_password;
mod note_pages;
mod oidc;
mod opds;
mod own_cover;
mod owner;
mod people;
mod plugins;
pub use plugins::install_stopped as install_plugin;
mod prepare;
mod push;
mod reader_data;
mod readers;
mod reading;
mod reading_apps;
mod routes;
mod running;
mod screen;
mod script_keys;
mod search;
mod serve;
mod served;
mod sessions;
mod setup;
mod setup_progress;
mod shared;
mod sign_in;
mod signed_in;
mod speech;
mod starts;
mod study;
mod study_ops;
pub(crate) mod support;
mod table;
mod test_me;
mod tidy;
mod tidying;
mod tv;
mod updates;
mod upkeep;
pub use tv::live::Closing;
pub use upkeep::{Restart, Upkeep, command_here};
mod voice;
mod whole_covers;
mod writer;

use crate::Services;
use axum::extract::Request;
use axum::response::Response;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use table::{admits, segment};
use wordperch_address_api::Addresses as _;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_store::Store;
use wordperch_updates_api::Updates as _;

#[derive(Debug)]
pub struct ApiConfig {
    pub state: PathBuf,
    pub assets: PathBuf,
    pub backups: PathBuf,
    pub origins: Vec<String>,
    pub identity: wordperch_accounts_api::identity::Environment,
    pub key_file: Option<PathBuf>,
    pub kavita_url: Option<String>,
    pub kavita_ca: Option<PathBuf>,
    pub catalog_page_size: u32,
    pub boot: String,
    pub push: wordperch_notify_api::sender::Options,
    pub push_round: std::time::Duration,
    pub automation: wordperch_notify_api::automations::Options,
    pub ai: wordperch_intelligence_api::settings::AiOptions,
    pub intelligence: Intelligence,
    pub plugins: Plugins,
    pub shared: PathBuf,
    pub address: Option<wordperch_address_api::Place>,
    pub updates: Option<PathBuf>,
    pub upkeep: Upkeep,
    pub development_mode: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Plugins {
    pub folder: PathBuf,
    pub shelf: wordperch_plugins_api::market::ShelfSource,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Intelligence {
    pub ai_providers: bool,
    pub comparisons: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Startup {
    pub ai_swept: bool,
}

pub fn permissions_ready<S: Services>() -> Result<(), String> {
    use wordperch_permissions_api::Permissions as _;
    S::Permissions::ready().map_err(|problem| format!("the permission policies can't be used: {problem}"))
}

impl Startup {
    pub fn before_serving<S: Services>(config: &ApiConfig) -> Self {
        installation_key::before_serving(config);
        library_start::before_serving::<S>(config);
        let ai_swept = ai::sweep_before_start::<S>(&config.state);
        Self { ai_swept }
    }
}

#[derive(Debug)]
pub struct Api<S: Services> {
    config: ApiConfig,
    base: String,
    routes: fallback::Tree,
    store: OnceLock<Arc<Store>>,
    pairing: limit::Bucket,
    agent_requests: wordperch_accounts_api::agent_requests::AgentRequests,
    sign_in: limit::Bucket,
    admin_access: limit::Bucket,
    devices_seen: signed_in::Seen,
    passkeys: S::AccountPasskeys,
    redeemed: wordperch_accounts_api::redeemed::RedeemedCode,
    password_attempts: wordperch_accounts_api::attempts::Attempts,
    password_slots: Arc<tokio::sync::Semaphore>,
    kavita: std::sync::Mutex<Option<(String, S::KavitaClient)>>,
    oidc_limit: limit::Bucket,
    reading_apps: limit::Bucket,
    agents: limit::Bucket,
    turns: wordperch_mcp_api::turn::TurnTokens,
    floor: wordperch_intelligence_api::voice::acts::Floor,
    identity: sign_in::Identity<S::AccountsOidc>,
    served: AtomicBool,
    exports: export::Tickets,
    library_setup: tokio::sync::Mutex<()>,
    folders: catalog::native::Cache<S::FolderProvider>,
    adding: adding::Checking,
    format_checked: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    silent: catalog::Silent,
    listings: catalog::Listings,
    reached: catalog::Reached,
    access_written: std::sync::Mutex<std::collections::HashMap<String, i64>>,
    live_writers: std::sync::Mutex<std::collections::HashMap<String, (i64, Option<String>)>>,
    prepare: prepare::State,
    threads: OnceLock<Arc<crate::hosts::Threads<S>>>,
    ledgers: wordperch_intelligence_api::spaces::Ledgers,
    sweep_pending: bool,
    agent_host: agents::Agents,
    ai_accounts: ai_accounts::Held<S>,
    open_router: ai::OpenRouterModels<S>,
    study: study_ops::State<S>,
    catch_up: catch_up::State,
    plugins: plugins::Held<S>,
    updating: marketplace::Updating,
    speech: speech::Held,
    audiobooks: audiobooks::State,
    music: music::State,
    screen: screen::State,
    voice: voice::Held,
    queue: jobs::Queue,
    tidying: tidying::Turns,
    backups: backups::State,
    copies: copies::State,
    alerts: alerts::State,
    address: S::Address,
    updates: S::Updates,
    activity: activity::Activity,
    home: home::State,
    people: people::State,
    live: tv::live::Live,
    diagnostics: diagnostics::State<S::TelemetryRecords>,
    started: std::time::Instant,
    services: std::marker::PhantomData<fn() -> S>,
}

impl<S: Services> Api<S> {
    pub(crate) fn new(config: ApiConfig, base: String, startup: Startup) -> Self {
        let config_assets = config.assets.clone();
        let address = S::Address::open(config.address.clone());
        let updates = S::Updates::open(config.updates.clone());
        let sweep_pending = !startup.ai_swept;
        Self {
            config,
            routes: fallback::Tree::new(&base),
            diagnostics: diagnostics::State::new(&base),
            base,
            store: OnceLock::new(),
            served: AtomicBool::new(false),
            pairing: limit::Bucket::new(180, 60),
            agent_requests: wordperch_accounts_api::agent_requests::AgentRequests::default(),
            sign_in: limit::Bucket::new(15, 60),
            admin_access: limit::Bucket::new(30, 60),
            devices_seen: signed_in::Seen::default(),
            passkeys: S::AccountPasskeys::default(),
            redeemed: wordperch_accounts_api::redeemed::RedeemedCode::default(),
            password_attempts: wordperch_accounts_api::attempts::Attempts::default(),
            password_slots: Arc::new(tokio::sync::Semaphore::new(2)),
            kavita: std::sync::Mutex::new(None),
            oidc_limit: limit::Bucket::new(60, 60),
            reading_apps: limit::Bucket::new(600, 60),
            agents: limit::Bucket::new(300, 60),
            turns: wordperch_mcp_api::turn::TurnTokens::default(),
            floor: wordperch_intelligence_api::voice::acts::Floor::default(),
            identity: sign_in::Identity::default(),
            speech: speech::Held::default(),
            audiobooks: audiobooks::State::default(),
            music: music::State::default(),
            screen: screen::State::default(),
            voice: voice::Held::default(),
            exports: export::Tickets::default(),
            library_setup: tokio::sync::Mutex::new(()),
            folders: catalog::native::Cache::default(),
            adding: adding::Checking::default(),
            format_checked: Arc::default(),
            silent: catalog::Silent::default(),
            listings: catalog::Listings::default(),
            reached: catalog::Reached::default(),
            access_written: std::sync::Mutex::default(),
            live_writers: std::sync::Mutex::default(),
            prepare: prepare::State::new(config_assets),
            threads: OnceLock::new(),
            ledgers: wordperch_intelligence_api::spaces::Ledgers::default(),
            sweep_pending,
            agent_host: agents::Agents::default(),
            ai_accounts: ai_accounts::Held::default(),
            open_router: ai::OpenRouterModels::default(),
            study: study_ops::State::default(),
            catch_up: catch_up::State::default(),
            plugins: plugins::Held::default(),
            updating: marketplace::Updating::default(),
            queue: jobs::Queue::default(),
            tidying: tidying::Turns::default(),
            backups: backups::State::default(),
            copies: copies::State::default(),
            alerts: alerts::State::default(),
            address,
            updates,
            activity: activity::Activity::default(),
            home: home::State::default(),
            people: people::State::default(),
            live: tv::live::Live::default(),
            started: std::time::Instant::now(),
            services: std::marker::PhantomData,
        }
    }

    fn aead(&self) -> Option<Arc<wordperch_crypto::tink::Aead>> {
        if let Some(aead) = self.identity.key.get() {
            return Some(Arc::clone(aead));
        }
        let aead = Arc::new(wordperch_crypto::tink::read_key(self.config.key_file.as_deref()?).ok()?);
        Some(Arc::clone(self.identity.key.get_or_init(|| aead)))
    }

    fn kavita(&self, base: &str) -> Option<S::KavitaClient> {
        let mut cached = self.kavita.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, client)) = cached.as_ref()
            && at == base
        {
            return Some(client.clone());
        }
        let client =
            <S::KavitaClient as wordperch_kavita_api::client::Client>::new(base, self.config.kavita_ca.as_deref())
                .ok()?;
        *cached = Some((base.to_owned(), client.clone()));
        Some(client)
    }

    pub(crate) fn start(self: &Arc<Self>) {
        if self.config.upkeep.rehearsal {
            return;
        }
        diagnostics::spawn(self);
        oidc::spawn_rounds(self);
        catalog_sync::spawn(self);
        prepare::start(self);
        jobs::spawn(self);
        alerts::spawn(self);
        address::spawn(self);
        copies::spawn(self);
        cover_checks::spawn(self);
        updates::spawn(self);
        tidying::spawn(self);
        study::spawn_sweep(self);
        push::spawn(self);
        automations::spawn(self);
        agents::start(self);
        plugins::start(self);
        marketplace::start(self);
        helpers::spawn(self);
        screen::spawn(self);
        home::spawn(self);
        people::spawn(self);
        catalog::native::start(self);
        adding::start(self);
    }

    pub(crate) fn owns(&self, request: &Request) -> bool {
        !support::malformed_escape(request.uri().path())
            && self.route(request.method(), request.uri().path()).is_some_and(|route| {
                route.mcp() || script_keys::keyed::<S>(request.headers()) || admits(&route, request)
            })
    }

    pub(crate) async fn refuse_key(self: &Arc<Self>, request: Request) -> Result<Request, Response> {
        if !Self::keyed(&request) {
            return Ok(request);
        }
        let (_, key) = script_keys::check(self, request).await?;
        let refusal = support::error(crate::StatusCode::FORBIDDEN, "api_key_scope");
        Err(script_keys::logged(self, key, refusal))
    }

    pub(crate) fn keyed(request: &Request) -> bool {
        script_keys::keyed::<S>(request.headers())
    }

    fn invalidate_study(&self, reader: &str, token: &str) {
        self.study.forget_session(reader, token);
    }

    fn cookie_path(&self) -> &str {
        if self.base.is_empty() { "/" } else { &self.base }
    }

    fn trusted(&self, origin: Option<&str>) -> bool {
        origin.is_some_and(|origin| self.config.origins.iter().any(|o| o == origin))
    }

    fn store(&self) -> Result<Arc<Store>, wordperch_store::Error> {
        if let Some(store) = self.store.get() {
            return Ok(Arc::clone(store));
        }
        let store = Arc::new(Store::open(self.config.state.join(wordperch_store::DATABASE_FILE))?);
        Ok(Arc::clone(self.store.get_or_init(|| store)))
    }

    fn threads(&self) -> Result<Arc<crate::hosts::Threads<S>>, wordperch_store::Error> {
        if let Some(threads) = self.threads.get() {
            return Ok(Arc::clone(threads));
        }
        let store = self.store()?;
        Ok(Arc::clone(self.threads.get_or_init(|| {
            if self.sweep_pending {
                ai::sweep_late::<S>(&store);
            }
            let tasks = crate::hosts::Tasks::<S>::new(store);
            Arc::new(crate::hosts::Threads::<S>::new(tasks))
        })))
    }

    fn space_changed(&self, reader: &str, book: &str) {
        self.shared_changed(reader, wordperch_intelligence_api::spaces::Space::Book(book.to_owned()));
    }

    fn shared_changed(&self, reader: &str, space: wordperch_intelligence_api::spaces::Space) {
        use wordperch_intelligence_api::tasks::store::Tasks as _;
        use wordperch_intelligence_api::threads::Threads as _;
        if let Some(threads) = self.threads.get() {
            let changed = wordperch_intelligence_api::tasks::model::Event::Space(space);
            threads.tasks().announce(reader, changed);
        }
    }

    fn pages_changed(&self, reader: &str, change: Option<&str>, pages: Vec<(String, i64)>) {
        use wordperch_intelligence_api::tasks::store::Tasks as _;
        use wordperch_intelligence_api::threads::Threads as _;
        let Some(threads) = self.threads.get() else {
            return;
        };
        for (page, revision) in pages {
            let changed = wordperch_intelligence_api::tasks::model::Event::Notebook {
                page,
                revision,
                change: change.map(str::to_owned),
            };
            threads.tasks().announce(reader, changed);
        }
    }

    async fn db<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Store) -> wordperch_store::Result<T> + Send + 'static,
    ) -> wordperch_store::Result<T> {
        let api = Arc::clone(self);
        tokio::task::spawn_blocking(wordperch_signals::trace::database(move || {
            let store = api.store()?;
            work(&store)
        }))
        .await
        .unwrap_or_else(|_| Err(wordperch_store::Error::Internal("the request's database work failed")))
    }
}
