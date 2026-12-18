//! The `/api/v2` routes, OPDS and `/mcp`, moved from Kotlin one group at a time.
//!
//! [`Api::serve`] takes a request when it matches a route by method and path. A script's API key in
//! `Authorization` is checked, refused and logged first, as Kotlin's `enforceApiKeys` does before any route
//! ([`script_keys`]); a key the route allows goes on with the request, and any other `Authorization` is left alone.
//! The exceptions are OPDS under `{base}/opds` ([`opds`]), where only a single `Basic` header (a reading-app
//! password) is taken, and `{base}/mcp` ([`mcp`]), where only a single `Bearer` agent or chat-turn token is. A
//! request no route takes goes to [`Api::fallback`], which answers as Kotlin's routing did without a route, and a
//! case a handler leaves unanswered gets Ktor's bare 500 there.

// A request given back unanswered is moved once, so its size in `Err` costs nothing worth boxing.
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

/// What the account routes need from the installation.
#[derive(Debug)]
pub struct ApiConfig {
    /// `WORDPERCH_STATE_DIR`: the database lives here.
    pub state: PathBuf,
    /// `WORDPERCH_ASSETS_DIR`: the sign-in wall's covers live under `showcase/` here.
    pub assets: PathBuf,
    /// `WORDPERCH_BACKUP_DIR`, else `backups` in the state folder: where backup jobs write.
    pub backups: PathBuf,
    /// The origins writes must come from: `http://127.0.0.1:{local}`, `http://localhost:{local}` and
    /// `WORDPERCH_PUBLIC_ORIGIN`, as Kotlin's `WebConfig.origins`.
    pub origins: Vec<String>,
    /// What the environment says about sign-in: its identity provider, if any, and the callback address.
    pub identity: wordperch_accounts::identity::Environment,
    /// `WORDPERCH_KEY_FILE`: the installation key, read once the server serves a library.
    pub key_file: Option<PathBuf>,
    /// `WORDPERCH_KAVITA_URL`: the first library when the database has none yet (Kotlin `LibrarySetup.initialOrigin`).
    pub kavita_url: Option<String>,
    /// `WORDPERCH_KAVITA_CA_FILE`: the only CAs an `https` Kavita is trusted with.
    pub kavita_ca: Option<PathBuf>,
    /// `WORDPERCH_ALLOW_READER_ADMISSION=true`: any Kavita account may join without an invitation.
    pub admit_readers: bool,
    /// `WORDPERCH_CATALOG_PAGE_SIZE`, 1 to 100, else 30: how many series a page of the live listing asks Kavita for
    /// before a reader's first sync (Kotlin `Library.pageSize`).
    pub catalog_page_size: u32,
    /// This start's boot ID (Kotlin `BootId.current`). Reading leases (an evidence writer's, a shared session's) are
    /// live only under the boot they were written in, so none survives a restart.
    pub boot: String,
    /// How the server delivers push (`WORDPERCH_PUSH_*`), and how often the push round runs: every minute, or
    /// `WORDPERCH_PUSH_ROUND_SECONDS` in tests.
    pub push: wordperch_notify::sender::Options,
    pub push_round: std::time::Duration,
    /// What the owner decides about readers' automations (`WORDPERCH_AUTOMATION_*`).
    pub automation: wordperch_notify::automations::Options,
    /// The AI providers the environment lists and OpenRouter's API (`WORDPERCH_AI_PROVIDERS`, M8 slice 2).
    pub ai: wordperch_intelligence::settings::AiOptions,
    /// What the environment says about Intelligence.
    pub intelligence: Intelligence,
    /// Where the WebAssembly plugins are (M9).
    pub plugins: Plugins,
}

/// The plugin host's folder (M9).
#[derive(Debug, Clone, Default)]
pub struct Plugins {
    /// `WORDPERCH_PLUGINS_DIR`, else `plugins` in the state folder, as Kotlin reads it.
    pub folder: PathBuf,
}

/// Intelligence's settings (M8).
#[derive(Debug, Clone, Copy, Default)]
pub struct Intelligence {
    /// `WORDPERCH_AI_PROVIDERS` names a provider: readers may have AI accounts.
    pub ai_providers: bool,
    /// `WORDPERCH_MODEL_COMPARISON=true`: readers may compare two models' study answers.
    pub comparisons: bool,
}

/// What the server did for Intelligence before it started serving (S9).
#[derive(Debug, Default)]
pub struct Startup {
    /// The AI tasks the last start left queued or running were marked failed here (`server_restarted`).
    pub ai_swept: bool,
    /// The agent host, built once the containers the last start left were removed.
    agent_host: Option<Arc<wordperch_agents::host::AgentHost>>,
}

impl Startup {
    /// Runs once the database is migrated and before the server listens: the library's start-up writes
    /// ([`library_start`]), the AI task sweep, then the agent host with
    /// its container sweep (`AgentRuntime::sweep`), which then starts the image updates and the proxies' supervision
    /// as Kotlin's did.
    pub async fn before_serving(config: &ApiConfig) -> Self {
        // Kotlin's `LibrarySetup.load` built the `Library` (its key move and ISBN fill) before anything else started.
        library_start::before_serving(config);
        let ai_swept = ai::sweep_before_start(&config.state);
        let agent_host = agents::before_serving(&config.state).await;
        Self { ai_swept, agent_host }
    }
}

/// The routes Rust answers, and what they share.
#[derive(Debug)]
pub struct Api {
    config: ApiConfig,
    base: String,
    /// Kotlin's routing tree under `base`, for a request no route here takes ([`fallback`]).
    routes: fallback::Tree,
    store: OnceLock<Arc<Store>>,
    /// `display-pairing`: 180 requests a minute for the whole installation.
    pairing: limit::Bucket,
    /// `reader-sign-in`: 15 Kavita sign-ins a minute for the whole installation.
    sign_in: limit::Bucket,
    /// The active library's Kavita client, for its base URL.
    kavita: std::sync::Mutex<Option<(String, wordperch_kavita::Kavita)>>,
    /// `oidc-sign-in`: 60 requests a minute for the whole installation.
    oidc_limit: limit::Bucket,
    /// `reading-apps`: 600 OPDS requests a minute for the whole installation.
    reading_apps: limit::Bucket,
    /// `agents`: 300 MCP requests a minute for the whole installation.
    agents: limit::Bucket,
    /// Chat turns' tokens for `/mcp` (`TurnTokens`): none is minted yet.
    turns: wordperch_mcp::turn::TurnTokens,
    identity: sign_in::Identity,
    /// Whether this server has served the library readers sign in to ([`served`]): once it does, it always does.
    served: AtomicBool,
    /// One-use links to a reader's export, five minutes each (Kotlin `exportTickets`, S11).
    exports: export::Tickets,
    /// Kotlin's `LibrarySetup.lock`: one change to the libraries at a time.
    library_setup: tokio::sync::Mutex<()>,
    /// Kotlin's `Catalog.formatChecked`: the readers, by `connection/principal`, whose first request since the
    /// server started has checked for series read in an older way.
    format_checked: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    /// Kotlin's `accessWritten`: when this process last confirmed each reader's offline access to a book, by
    /// `principal\nwork` (S9).
    access_written: std::sync::Mutex<std::collections::HashMap<String, i64>>,
    /// Kotlin's `Library.writers`: each series' first writer for the live listing, by `connection/series`, with when
    /// it was read in milliseconds; kept six hours.
    live_writers: std::sync::Mutex<std::collections::HashMap<String, (i64, Option<String>)>>,
    /// Preparing books: the files fetched and verified, the originals kept, pages drawn and one-time links (M6).
    prepare: prepare::State,
    /// The reader's AI tasks and conversations, on the shared store once first needed (M8 slice 7a).
    threads: OnceLock<Arc<wordperch_intelligence::threads::Threads>>,
    /// The start-up AI task sweep couldn't run before serving (a failure): it runs when the task store is first
    /// made, before any task of this process exists.
    sweep_pending: bool,
    /// The agent host, built at start (M8 slice 5).
    agent_host: agents::Agents,
    /// Readers' own AI accounts, their sign-ins and handoffs (M8 slice 6).
    ai_accounts: ai_accounts::Held,
    /// OpenRouter's public model list for the chat's menu (M8 slice 7b).
    open_router: ai::OpenRouterModels,
    /// Study's prepared tickets and drafts in this process (M8 slice 7b).
    study: study_ops::State,
    /// The WebAssembly plugin host (M9).
    plugins: plugins::Held,
    /// The job queue's start: runners claim nothing before it put back what the last process left running.
    queue: jobs::Queue,
    /// Home's catalogue version and what it built from the catalogue (M10 S5a).
    home: home::State,
    /// When the routes were made: Admin's uptime counts from here.
    started: std::time::Instant,
}

/// Which of Rust's routes a request names, with its path parameter.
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
    /// Kotlin's `display-pairing` bucket covers the pairing routes, and a study ticket's state and cancel.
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

    /// Kotlin's `oidc-sign-in` bucket covers the provider's round trip and back-channel logout.
    const fn oidc(&self) -> bool {
        matches!(self, Self::OidcStart | Self::OidcCallback | Self::OidcLogout)
    }
}

/// Whether Rust may answer `route` for `request` once its script key, if any, was checked: any `Authorization` but
/// on OPDS, where only a single `Basic` header is taken (a reading-app password).
fn admits(route: &Route, request: &Request) -> bool {
    match route {
        Route::Opds(_) => opds::basic_only(request.headers()),
        // Without its upgrade headers Ktor's routing refuses it (400) before the route runs: see `fallback`.
        Route::Voice(voice::Route::Live) => fallback::upgrading(request.headers()),
        _ => true,
    }
}

/// Home's routes and a book's own pages.
fn pages(method: &Method, local: &str) -> Option<Route> {
    home::route(method, local)
        .map(Route::Home)
        .or_else(|| detail::route(method, local).map(Route::BookPage))
}

/// Intelligence's routes: tasks and conversations, readers' accounts, Talk, Ask, then Study and the model settings.
fn intelligence(method: &Method, local: &str) -> Option<Route> {
    ai::route(method, local)
        .map(Route::Ai)
        .or_else(|| ai_accounts::route(method, local).map(Route::AiAccounts))
        .or_else(|| voice::route(method, local).map(Route::Voice))
        .or_else(|| ask::route(method, local).map(Route::Ask))
        .or_else(|| study_ops::route(method, local).map(Route::StudyOps))
}

/// One path segment as Ktor's `{id}` gives it: non-empty and percent-decoded.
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

    /// The installation key, read once from `WORDPERCH_KEY_FILE`; `None` while it won't load.
    fn aead(&self) -> Option<Arc<wordperch_crypto::tink::Aead>> {
        if let Some(aead) = self.identity.key.get() {
            return Some(aead.clone());
        }
        let aead = Arc::new(wordperch_crypto::tink::read_key(self.config.key_file.as_deref()?).ok()?);
        Some(self.identity.key.get_or_init(|| aead).clone())
    }

    /// A client for the Kavita at `base`, kept while the active library stays there; `None` when the CA bundle is
    /// unusable (the server then serves no library either, as Kotlin served none).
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

    /// Starts the background work that comes with the routes: the identity-provider round, the job queue with its
    /// runners (catalogue syncs, pages, backups), the minute sweep and the other rounds.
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

    /// Whether `request` names a route here that may answer it ([`admits`]), or one whose script key is checked
    /// first. `/mcp` is always looked at, to count it in the `agents` bucket. A path with a malformed escape is the
    /// fallback's, which refuses it as Ktor did before routing.
    pub(crate) fn owns(&self, request: &Request) -> bool {
        !support::malformed_escape(request.uri().path())
            && self.route(request.method(), request.uri().path()).is_some_and(|route| {
                matches!(route, Route::Mcp(_)) || script_keys::keyed(request.headers()) || admits(&route, request)
            })
    }

    /// Kotlin's API-key check on a request Rust answers outside the routes here (health, the release and the web
    /// reader's files): `ApiRoutes` lists none of them, so a script's key gets its refusal, logged when the key is
    /// live. Any other request comes back as it was.
    pub(crate) async fn refuse_key(self: &Arc<Self>, request: Request) -> Result<Request, Response> {
        if !Self::keyed(&request) {
            return Ok(request);
        }
        script_keys::check(self, request).await.map(|(request, _)| request)
    }

    /// Whether `request` carries a script's key in form, which is checked before anything answers it.
    pub(crate) fn keyed(request: &Request) -> bool {
        script_keys::keyed(request.headers())
    }

    /// The rate-limit bucket a route spends from, if any; `signing_in` for a Kavita sign-in Rust answers.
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

    /// The script-key check, then Ktor's refusal of a query it can't decode, which every route it finds gets before
    /// the route runs.
    async fn checked(self: &Arc<Self>, request: Request) -> Result<(Request, Option<script_keys::KeyUse>), Response> {
        let (request, key) = script_keys::check(self, request).await?;
        if crate::query::Query::of(request.uri()).is_err() {
            return Err(script_keys::logged(self, key, crate::query::refused()));
        }
        Ok((request, key))
    }

    /// Answers `request` if it names a route here, or gives it back unanswered for [`Api::fallback`].
    #[allow(clippy::too_many_lines, reason = "the route table: one arm per route")]
    pub(crate) async fn serve(self: &Arc<Self>, request: Request) -> Result<Response, Request> {
        let Some(route) = self.route(request.method(), request.uri().path()) else {
            return Err(request);
        };
        let (mut request, key) = match self.checked(request).await {
            Ok(checked) => checked,
            Err(refusal) => return Ok(refusal),
        };
        if request.extensions().get::<Respelled>().is_some() {
            // Kotlin checks the path as sent before routing; the route then checks nothing more (`edition::permitted`).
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
            Route::Me => sessions::me(self, request).await,
            Route::Logout => sessions::logout(self, request).await,
            Route::Capabilities => sessions::capabilities(self, request).await,
            Route::PairingCreate => display::create(self, request).await,
            Route::PairingReview => display::review(self, request).await,
            Route::PairingApprove(id) => display::approve(self, request, id).await,
            Route::PairingCancel(id) => display::cancel(self, request, id).await,
            Route::PairingExchange(id) => display::exchange(self, request, id).await,
            Route::DisplayCurrent => Ok(display::current(self, request).await),
            Route::DisplayDisconnect => Ok(display::disconnect(self, request).await),
            Route::DevicesList => display::list(self, request).await,
            Route::DeviceRevoke(id) => display::revoke(self, request, id).await,
            Route::AdminKeys => Ok(keys::admin_list(self, request).await),
            Route::KavitaSignIn => match ready {
                Some(ready) => Ok(admission::sign_in(self, request, ready).await),
                None => Err(request),
            },
            Route::Invite => admission::invite(self, request).await,
            Route::SetupProgress => Ok(admission::setup_progress(self, request).await),
            Route::SetupChange => Ok(admission::setup_change(self, request).await),
            Route::AdminKeyCreate => Ok(keys::admin_create(self, request).await),
            Route::AdminKeyRevoke(id) => Ok(keys::admin_revoke(self, request, id).await),
            Route::ReaderKeyCreate => keys::reader_create(self, request).await,
            Route::ReaderKeyRevoke(id) => keys::reader_revoke(self, request, id).await,
            Route::OidcStart => oidc::start(self, request).await,
            Route::OidcCallback => oidc::callback(self, request).await,
            Route::OidcLogout => oidc::back_channel(self, request).await,
            Route::MySignIn => sign_in::mine(self, request).await,
            Route::MyOidcUnlink => sign_in::unlink(self, request).await,
            Route::AdminSignIn => sign_in::admin(self, request).await,
            Route::AdminSignInSave => sign_in::save(self, request).await,
            Route::AdminSignInRemove => sign_in::remove(self, request).await,
            Route::AdminPasswordSignIn => sign_in::password(self, request).await,
            Route::AdminGroups => sign_in::groups(self, request).await,
            Route::SignInMethods => sign_in::methods(self, request).await,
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

    /// A plugin route (M9 slice 6).
    fn plugin_route(method: &Method, local: &str) -> Option<Route> {
        plugins::route(method, local).map(Route::Plugins)
    }

    #[allow(clippy::too_many_lines, reason = "the route table: one arm per route")]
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

    /// Fences the study work of the reader session `token`, as Kotlin's own sign-out does.
    fn invalidate_study(&self, reader: &str, token: &str) {
        self.study.forget_session(reader, token);
    }

    /// The cookie path Kotlin sets: the base path, or `/`.
    fn cookie_path(&self) -> &str {
        if self.base.is_empty() { "/" } else { &self.base }
    }

    fn trusted(&self, origin: Option<&str>) -> bool {
        origin.is_some_and(|origin| self.config.origins.iter().any(|o| o == origin))
    }

    /// The database, opened on first use. The `wordperch` binary migrated it before it started serving
    /// (`wordperch_store::migrate`, M10 slice S1).
    fn store(&self) -> Result<Arc<Store>, wordperch_accounts::Error> {
        if let Some(store) = self.store.get() {
            return Ok(store.clone());
        }
        let store = Arc::new(Store::open(self.config.state.join(wordperch_store::DATABASE_FILE))?);
        Ok(self.store.get_or_init(|| store).clone())
    }

    /// The AI task store and conversations, made once on the shared store.
    fn threads(&self) -> Result<Arc<wordperch_intelligence::threads::Threads>, wordperch_accounts::Error> {
        if let Some(threads) = self.threads.get() {
            return Ok(threads.clone());
        }
        let store = self.store()?;
        // Made once; a second caller waits, so the late sweep runs before any task this process starts.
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

    /// Runs `work` on the database from a blocking thread.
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

    /// Whether this server serves the library readers sign in to ([`served`]). Always `Some`: the `None` once meant
    /// the Kotlin child couldn't be asked (gone in M10 slice S8); new code calls [`Api::serves_library`].
    async fn library_served(&self) -> Option<bool> {
        Some(self.serves_library().await)
    }
}
