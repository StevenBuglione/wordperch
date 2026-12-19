#![allow(clippy::result_large_err)]

mod account;
mod admission;
mod agents;
mod ai;
mod ai_accounts;
mod ai_settings;
mod annotations;
mod ask;
mod assistant;
mod automations;
mod book;
mod books;
mod browse;
mod catalog;
mod catalog_sync;
mod covers;
mod detail;
mod display;
mod edition;
mod export;
mod failure;
mod fallback;
mod home;
mod jobs;
mod keys;
mod library_setup;
mod library_start;
mod limit;
pub(crate) use fallback::{Respelled, decoded as decoded_segment};
mod lists;
mod mcp;
mod metadata;
mod oidc;
mod opds;
mod owner;
mod plugins;
pub use plugins::install_stopped as install_plugin;
mod prepare;
mod push;
mod reader_data;
mod readers;
mod reading;
mod reading_apps;
mod running;
mod script_keys;
mod search;
mod served;
mod sessions;
mod setup;
mod shared;
mod sign_in;
mod study;
mod study_ops;
pub(crate) mod support;
mod tv;
mod voice;
mod writer;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use wordperch_store::Store;

#[derive(Debug)]
pub struct ApiConfig {
    pub state: PathBuf,
    pub assets: PathBuf,
    pub backups: PathBuf,
    pub origins: Vec<String>,
    pub identity: wordperch_accounts::identity::Environment,
    pub key_file: Option<PathBuf>,
    pub kavita_url: Option<String>,
    pub kavita_ca: Option<PathBuf>,
    pub admit_readers: bool,
    pub catalog_page_size: u32,
    pub boot: String,
    pub push: wordperch_notify::sender::Options,
    pub push_round: std::time::Duration,
    pub automation: wordperch_notify::automations::Options,
    pub ai: wordperch_intelligence::settings::AiOptions,
    pub intelligence: Intelligence,
    pub plugins: Plugins,
}

#[derive(Debug, Clone, Default)]
pub struct Plugins {
    pub folder: PathBuf,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Intelligence {
    pub ai_providers: bool,
    pub comparisons: bool,
}

#[derive(Debug, Default)]
pub struct Startup {
    pub ai_swept: bool,
    agent_host: Option<Arc<wordperch_agents::host::AgentHost>>,
}

impl Startup {
    pub async fn before_serving(config: &ApiConfig) -> Self {
        library_start::before_serving(config);
        let ai_swept = ai::sweep_before_start(&config.state);
        let agent_host = agents::before_serving(&config.state).await;
        Self { ai_swept, agent_host }
    }
}

#[derive(Debug)]
pub struct Api {
    config: ApiConfig,
    base: String,
    routes: fallback::Tree,
    store: OnceLock<Arc<Store>>,
    pairing: limit::Bucket,
    sign_in: limit::Bucket,
    kavita: std::sync::Mutex<Option<(String, wordperch_kavita::Kavita)>>,
    oidc_limit: limit::Bucket,
    reading_apps: limit::Bucket,
    agents: limit::Bucket,
    turns: wordperch_mcp::turn::TurnTokens,
    identity: sign_in::Identity,
    served: AtomicBool,
    exports: export::Tickets,
    library_setup: tokio::sync::Mutex<()>,
    format_checked: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    access_written: std::sync::Mutex<std::collections::HashMap<String, i64>>,
    live_writers: std::sync::Mutex<std::collections::HashMap<String, (i64, Option<String>)>>,
    prepare: prepare::State,
    threads: OnceLock<Arc<wordperch_intelligence::threads::Threads>>,
    sweep_pending: bool,
    agent_host: agents::Agents,
    ai_accounts: ai_accounts::Held,
    open_router: ai::OpenRouterModels,
    study: study_ops::State,
    plugins: plugins::Held,
    queue: jobs::Queue,
    home: home::State,
    started: std::time::Instant,
}

#[derive(Debug, Clone)]
enum Route {
    SetupStatus,
    SetupClaim,
    Me,
    Logout,
    Capabilities,
    PairingCreate,
    PairingReview,
    PairingApprove(String),
    PairingCancel(String),
    PairingExchange(String),
    DisplayCurrent,
    DisplayDisconnect,
    DevicesList,
    DeviceRevoke(String),
    AdminKeys,
    KavitaSignIn,
    Invite,
    SetupProgress,
    SetupChange,
    AdminKeyCreate,
    AdminKeyRevoke(String),
    ReaderKeyCreate,
    ReaderKeyRevoke(String),
    OidcStart,
    OidcCallback,
    OidcLogout,
    MySignIn,
    MyOidcUnlink,
    AdminSignIn,
    AdminSignInSave,
    AdminSignInRemove,
    AdminPasswordSignIn,
    AdminGroups,
    SignInMethods,
    Readers(readers::Route),
    Account(account::Route),
    Catalog(catalog::Route),
    Annotation(annotations::Route),
    Book(books::Route),
    Cover(covers::Route),
    BookPage(detail::Route),
    Reading(reading::Route),
    Owner(owner::Route),
    LibrarySetup(library_setup::Route),
    Jobs(jobs::Route),
    Study(study::Route),
    Metadata(metadata::Route),
    ReadingApps(reading_apps::Route),
    Opds(opds::Route),
    Mcp(mcp::Route),
    Push(push::Route),
    Automations(automations::Route),
    Plugins(plugins::Route),
    Assistant(assistant::Route),
    Ai(ai::Route),
    Ask(ask::Route),
    AiAccounts(ai_accounts::Route),
    Voice(voice::Route),
    AiSettings(ai_settings::Route),
    Agents(agents::Route),
    StudyOps(study_ops::Route),
    Home(home::Route),
}

impl Route {
    const fn paired(&self) -> bool {
        match self {
            Self::StudyOps(route) => route.paired(),
            _ => matches!(
                self,
                Self::PairingCreate
                    | Self::PairingReview
                    | Self::PairingApprove(_)
                    | Self::PairingCancel(_)
                    | Self::PairingExchange(_)
            ),
        }
    }

    const fn oidc(&self) -> bool {
        matches!(self, Self::OidcStart | Self::OidcCallback | Self::OidcLogout)
    }
}

fn admits(route: &Route, request: &Request) -> bool {
    !matches!(route, Route::Voice(voice::Route::Live)) || fallback::upgrading(request.headers())
}

fn pages(method: &Method, local: &str) -> Option<Route> {
    home::route(method, local)
        .map(Route::Home)
        .or_else(|| detail::route(method, local).map(Route::BookPage))
}

fn intelligence(method: &Method, local: &str) -> Option<Route> {
    ai::route(method, local)
        .map(Route::Ai)
        .or_else(|| ai_accounts::route(method, local).map(Route::AiAccounts))
        .or_else(|| voice::route(method, local).map(Route::Voice))
        .or_else(|| ask::route(method, local).map(Route::Ask))
        .or_else(|| study_ops::route(method, local).map(Route::StudyOps))
}

fn segment(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.contains('/') {
        return None;
    }
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .ok()
        .map(std::borrow::Cow::into_owned)
}

impl Api {
    pub(crate) fn new(config: ApiConfig, base: String, startup: Startup) -> Self {
        let config_assets = config.assets.clone();
        let sweep_pending = !startup.ai_swept;
        Self {
            config,
            routes: fallback::Tree::new(&base),
            base,
            store: OnceLock::new(),
            served: AtomicBool::new(false),
            pairing: limit::Bucket::new(180, 60),
            sign_in: limit::Bucket::new(15, 60),
            kavita: std::sync::Mutex::new(None),
            oidc_limit: limit::Bucket::new(60, 60),
            reading_apps: limit::Bucket::new(600, 60),
            agents: limit::Bucket::new(300, 60),
            turns: wordperch_mcp::turn::TurnTokens::default(),
            identity: sign_in::Identity::default(),
            exports: export::Tickets::default(),
            library_setup: tokio::sync::Mutex::new(()),
            format_checked: Arc::default(),
            access_written: std::sync::Mutex::default(),
            live_writers: std::sync::Mutex::default(),
            prepare: prepare::State::new(config_assets),
            threads: OnceLock::new(),
            sweep_pending,
            agent_host: agents::Agents::preset(startup.agent_host),
            ai_accounts: ai_accounts::Held::default(),
            open_router: ai::OpenRouterModels::default(),
            study: study_ops::State::default(),
            plugins: plugins::Held::default(),
            queue: jobs::Queue::default(),
            home: home::State::default(),
            started: std::time::Instant::now(),
        }
    }

    fn aead(&self) -> Option<Arc<wordperch_crypto::tink::Aead>> {
        if let Some(aead) = self.identity.key.get() {
            return Some(aead.clone());
        }
        let aead = Arc::new(wordperch_crypto::tink::read_key(self.config.key_file.as_deref()?).ok()?);
        Some(self.identity.key.get_or_init(|| aead).clone())
    }

    fn kavita(&self, base: &str) -> Option<wordperch_kavita::Kavita> {
        let mut cached = self.kavita.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, client)) = cached.as_ref()
            && at == base
        {
            return Some(client.clone());
        }
        let client = wordperch_kavita::Kavita::new(base, self.config.kavita_ca.as_deref()).ok()?;
        *cached = Some((base.to_owned(), client.clone()));
        Some(client)
    }

    pub(crate) fn start(self: &Arc<Self>) {
        oidc::spawn_rounds(self);
        catalog_sync::spawn(self);
        prepare::start(self);
        jobs::spawn(self);
        study::spawn_sweep(self);
        push::spawn(self);
        automations::spawn(self);
        agents::start(self);
        plugins::start(self);
        home::spawn(self);
    }

    pub(crate) fn owns(&self, request: &Request) -> bool {
        !support::malformed_escape(request.uri().path())
            && self.route(request.method(), request.uri().path()).is_some_and(|route| {
                matches!(route, Route::Mcp(_)) || script_keys::keyed(request.headers()) || admits(&route, request)
            })
    }

    pub(crate) async fn refuse_key(self: &Arc<Self>, request: Request) -> Result<Request, Response> {
        if !Self::keyed(&request) {
            return Ok(request);
        }
        script_keys::check(self, request).await.map(|(request, _)| request)
    }

    pub(crate) fn keyed(request: &Request) -> bool {
        script_keys::keyed(request.headers())
    }

    fn bucket(&self, route: &Route, signing_in: bool) -> Option<&limit::Bucket> {
        if route.paired() {
            Some(&self.pairing)
        } else if route.oidc() {
            Some(&self.oidc_limit)
        } else if signing_in {
            Some(&self.sign_in)
        } else if matches!(route, Route::Opds(_)) {
            Some(&self.reading_apps)
        } else if matches!(route, Route::Mcp(_)) {
            Some(&self.agents)
        } else {
            None
        }
    }

    async fn checked(self: &Arc<Self>, request: Request) -> Result<(Request, Option<script_keys::KeyUse>), Response> {
        let (request, key) = script_keys::check(self, request).await?;
        if crate::query::Query::of(request.uri()).is_err() {
            return Err(script_keys::logged(self, key, crate::query::refused()));
        }
        Ok((request, key))
    }

    #[expect(clippy::too_many_lines, reason = "the route table: one arm per route")]
    pub(crate) async fn serve(self: &Arc<Self>, request: Request) -> Result<Response, Request> {
        let Some(route) = self.route(request.method(), request.uri().path()) else {
            return Err(request);
        };
        let (mut request, key) = match self.checked(request).await {
            Ok(checked) => checked,
            Err(refusal) => return Ok(refusal),
        };
        if request.extensions().get::<Respelled>().is_some() {
            let (parts, body) = request.into_parts();
            if let Err(refusal) = self.permitted(&parts).await {
                return Ok(script_keys::logged(self, key, refusal));
            }
            request = Request::from_parts(parts, body);
        }
        if !admits(&route, &request) {
            return Err(request);
        }
        let ready = if matches!(route, Route::KavitaSignIn) {
            Some(admission::prepare(self).await)
        } else {
            None
        };
        let bucket = match self.bucket(&route, ready.is_some()).map(limit::Bucket::spend) {
            Some(limit::Spend::Allowed(headers)) => Some(headers),
            Some(limit::Spend::Refused(reply)) => return Ok(script_keys::logged(self, key, reply)),
            None => None,
        };
        let reply = match route {
            Route::SetupStatus => setup::status(self).await,
            Route::SetupClaim => Ok(setup::claim(self, request).await),
            Route::Me => Ok(sessions::me(self, request).await),
            Route::Logout => Ok(sessions::logout(self, request).await),
            Route::Capabilities => Ok(sessions::capabilities(self, request).await),
            Route::PairingCreate => Ok(display::create(self, request).await),
            Route::PairingReview => Ok(display::review(self, request).await),
            Route::PairingApprove(id) => Ok(display::approve(self, request, id).await),
            Route::PairingCancel(id) => Ok(display::cancel(self, request, id).await),
            Route::PairingExchange(id) => Ok(display::exchange(self, request, id).await),
            Route::DisplayCurrent => Ok(display::current(self, request).await),
            Route::DisplayDisconnect => Ok(display::disconnect(self, request).await),
            Route::DevicesList => Ok(display::list(self, request).await),
            Route::DeviceRevoke(id) => Ok(display::revoke(self, request, id).await),
            Route::AdminKeys => Ok(keys::admin_list(self, request).await),
            Route::KavitaSignIn => {
                let ready = match ready {
                    Some(ready) => ready,
                    None => admission::prepare(self).await,
                };
                Ok(admission::sign_in(self, request, ready).await)
            }
            Route::Invite => admission::invite(self, request).await,
            Route::SetupProgress => Ok(admission::setup_progress(self, request).await),
            Route::SetupChange => Ok(admission::setup_change(self, request).await),
            Route::AdminKeyCreate => Ok(keys::admin_create(self, request).await),
            Route::AdminKeyRevoke(id) => Ok(keys::admin_revoke(self, request, id).await),
            Route::ReaderKeyCreate => Ok(keys::reader_create(self, request).await),
            Route::ReaderKeyRevoke(id) => Ok(keys::reader_revoke(self, request, id).await),
            Route::OidcStart => Ok(oidc::start(self, request).await),
            Route::OidcCallback => Ok(oidc::callback(self, request).await),
            Route::OidcLogout => Ok(oidc::back_channel(self, request).await),
            Route::MySignIn => Ok(sign_in::mine(self, request).await),
            Route::MyOidcUnlink => Ok(sign_in::unlink(self, request).await),
            Route::AdminSignIn => Ok(sign_in::admin(self, request).await),
            Route::AdminSignInSave => Ok(sign_in::save(self, request).await),
            Route::AdminSignInRemove => Ok(sign_in::remove(self, request).await),
            Route::AdminPasswordSignIn => Ok(sign_in::password(self, request).await),
            Route::AdminGroups => Ok(sign_in::groups(self, request).await),
            Route::SignInMethods => Ok(sign_in::methods(self).await),
            Route::Readers(route) => readers::serve(self, request, route).await,
            Route::Account(route) => account::serve(self, request, route).await,
            Route::Catalog(route) => catalog::serve(self, request, route).await,
            Route::Annotation(route) => annotations::serve(self, request, route).await,
            Route::Book(route) => books::serve(self, request, route).await,
            Route::Cover(route) => covers::serve(self, request, route).await,
            Route::BookPage(route) => detail::serve(self, request, route).await,
            Route::Reading(route) => reading::serve(self, request, route).await,
            Route::Owner(route) => owner::serve(self, request, route).await,
            Route::LibrarySetup(route) => library_setup::serve(self, request, route).await,
            Route::Jobs(route) => jobs::serve(self, request, route).await,
            Route::Study(route) => study::serve(self, request, route).await,
            Route::Metadata(route) => metadata::serve(self, request, route).await,
            Route::ReadingApps(route) => reading_apps::serve(self, request, route).await,
            Route::Opds(route) => opds::serve(self, request, route).await,
            Route::Mcp(route) => mcp::serve(self, request, route).await,
            Route::Push(route) => push::serve(self, request, route).await,
            Route::Automations(route) => automations::serve(self, request, route).await,
            Route::Plugins(route) => plugins::serve(self, request, route).await,
            Route::Assistant(route) => assistant::serve(self, request, route).await,
            Route::Ai(route) => ai::serve(self, request, route).await,
            Route::Ask(route) => ask::serve(self, request, route).await,
            Route::AiAccounts(route) => ai_accounts::serve(self, request, route).await,
            Route::Voice(route) => voice::serve(self, request, route).await,
            Route::AiSettings(route) => ai_settings::serve(self, request, route).await,
            Route::Agents(route) => agents::serve(self, request, route).await,
            Route::StudyOps(route) => study_ops::serve(self, request, route).await,
            Route::Home(route) => home::serve(self, request, route).await,
        }?;
        let reply = script_keys::logged(self, key, reply);
        Ok(match bucket {
            Some(headers) => limit::with_headers(reply, &headers),
            None => reply,
        })
    }

    fn plugin_route(method: &Method, local: &str) -> Option<Route> {
        plugins::route(method, local).map(Route::Plugins)
    }

    #[expect(clippy::too_many_lines, reason = "the route table: one arm per route")]
    fn route(&self, method: &Method, path: &str) -> Option<Route> {
        let local = path.strip_prefix(self.base.as_str())?;
        if local.starts_with("/opds") {
            return opds::route(method, local).map(Route::Opds);
        }
        if let Some(route) = mcp::route(method, local) {
            return Some(Route::Mcp(route));
        }
        let local = local.strip_prefix("/api/v2/")?;
        Some(match (method, local) {
            (method, local) if Self::plugin_route(method, local).is_some() => Self::plugin_route(method, local)?,
            (&Method::GET, "setup/status") => Route::SetupStatus,
            (&Method::POST, "setup/claim") => Route::SetupClaim,
            (&Method::GET, "me") => Route::Me,
            (&Method::POST, "auth/logout") => Route::Logout,
            (&Method::GET, "capabilities") => Route::Capabilities,
            (&Method::POST, "pairings") => Route::PairingCreate,
            (&Method::POST, "pairings/review") => Route::PairingReview,
            (&Method::GET, "display") => Route::DisplayCurrent,
            (&Method::DELETE, "display") => Route::DisplayDisconnect,
            (&Method::GET, "devices") => Route::DevicesList,
            (&Method::GET, "admin/keys") => Route::AdminKeys,
            (&Method::POST, "auth/kavita") => Route::KavitaSignIn,
            (&Method::POST, "admin/reader-invitations") => Route::Invite,
            (&Method::GET, "admin/setup") => Route::SetupProgress,
            (&Method::POST, "admin/setup") => Route::SetupChange,
            (&Method::POST, "admin/keys") => Route::AdminKeyCreate,
            (&Method::POST, "me/keys") => Route::ReaderKeyCreate,
            (&Method::GET, "auth/oidc/start") => Route::OidcStart,
            (&Method::GET, "auth/oidc/callback") => Route::OidcCallback,
            (&Method::POST, "auth/oidc/backchannel-logout") => Route::OidcLogout,
            (&Method::GET, "me/sign-in") => Route::MySignIn,
            (&Method::DELETE, "me/sign-in/oidc") => Route::MyOidcUnlink,
            (&Method::GET, "admin/sign-in") => Route::AdminSignIn,
            (&Method::PUT, "admin/sign-in") => Route::AdminSignInSave,
            (&Method::DELETE, "admin/sign-in") => Route::AdminSignInRemove,
            (&Method::PUT, "admin/sign-in/password") => Route::AdminPasswordSignIn,
            (&Method::PUT, "admin/sign-in/groups") => Route::AdminGroups,
            (&Method::GET, "auth/methods") => Route::SignInMethods,
            (&Method::DELETE, key) if key.starts_with("admin/keys/") => {
                Route::AdminKeyRevoke(segment(key.strip_prefix("admin/keys/")?)?)
            }
            (&Method::DELETE, key) if key.starts_with("me/keys/") => {
                Route::ReaderKeyRevoke(segment(key.strip_prefix("me/keys/")?)?)
            }
            (&Method::POST, pairing) if pairing.starts_with("pairings/") => {
                let (id, action) = pairing.strip_prefix("pairings/")?.split_once('/')?;
                let id = segment(id)?;
                match action {
                    "approve" => Route::PairingApprove(id),
                    "cancel" => Route::PairingCancel(id),
                    "exchange" => Route::PairingExchange(id),
                    _ => return None,
                }
            }
            (&Method::DELETE, device) if device.starts_with("devices/") => {
                Route::DeviceRevoke(segment(device.strip_prefix("devices/")?)?)
            }
            (&Method::POST, local) if local.starts_with("admin/library") && !local.starts_with("admin/libraries") => {
                Route::LibrarySetup(library_setup::route(local)?)
            }
            (method, local) if local.starts_with("admin/works/") || local.starts_with("admin/libraries") => {
                Route::Owner(owner::route(method, local)?)
            }
            (method, local) if local.starts_with("me/push/") => Route::Push(push::route(method, local)?),
            (method, local) if local.starts_with("me/automations") => {
                Route::Automations(automations::route(method, local)?)
            }
            (method, local) if readers::route(method, local).is_some() => {
                Route::Readers(readers::route(method, local)?)
            }
            (method, local) if local.starts_with("admin/jobs") || local == "jobs" || local == "display/jobs" => {
                Route::Jobs(jobs::route(method, local)?)
            }
            (method, local) if local.starts_with("admin/agent-runtime") => Route::Agents(agents::route(method, local)?),
            (method, local) if study::route(method, local).is_some() => Route::Study(study::route(method, local)?),
            (method, local) if intelligence(method, local).is_some() => intelligence(method, local)?,
            (method, local) if assistant::route(method, local).is_some() => {
                Route::Assistant(assistant::route(method, local)?)
            }
            (method, local) if ai_settings::route(method, local).is_some() => {
                Route::AiSettings(ai_settings::route(method, local)?)
            }
            (method, local) if metadata::route(method, local).is_some() => {
                Route::Metadata(metadata::route(method, local)?)
            }
            (method, local) if pages(method, local).is_some() => pages(method, local)?,
            (method, local) if local.starts_with("me/reading-apps") => {
                Route::ReadingApps(reading_apps::route(method, local)?)
            }
            (method, local) => match (
                reading::route(method, local),
                catalog::route(method, local),
                annotations::route(method, local),
            ) {
                (Some(route), _, _) => Route::Reading(route),
                (None, Some(route), _) => Route::Catalog(route),
                (None, None, Some(route)) => Route::Annotation(route),
                (None, None, None) => match (books::route(method, local), covers::route(method, local)) {
                    (Some(route), _) => Route::Book(route),
                    (None, Some(route)) => Route::Cover(route),
                    (None, None) => Route::Account(account::route(method, local)?),
                },
            },
        })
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

    fn store(&self) -> Result<Arc<Store>, wordperch_accounts::Error> {
        if let Some(store) = self.store.get() {
            return Ok(store.clone());
        }
        let store = Arc::new(Store::open(self.config.state.join(wordperch_store::DATABASE_FILE))?);
        Ok(self.store.get_or_init(|| store).clone())
    }

    fn threads(&self) -> Result<Arc<wordperch_intelligence::threads::Threads>, wordperch_accounts::Error> {
        if let Some(threads) = self.threads.get() {
            return Ok(threads.clone());
        }
        let store = self.store()?;
        Ok(self
            .threads
            .get_or_init(|| {
                if self.sweep_pending {
                    ai::sweep_late(&store);
                }
                let tasks = wordperch_intelligence::tasks::store::Tasks::new(store);
                Arc::new(wordperch_intelligence::threads::Threads::new(tasks))
            })
            .clone())
    }

    async fn db<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Store) -> wordperch_accounts::Result<T> + Send + 'static,
    ) -> wordperch_accounts::Result<T> {
        let api = self.clone();
        tokio::task::spawn_blocking(move || {
            let store = api.store()?;
            work(&store)
        })
        .await
        .unwrap_or_else(|_| {
            Err(wordperch_accounts::Error::Internal(
                "the request's database work failed",
            ))
        })
    }
}
