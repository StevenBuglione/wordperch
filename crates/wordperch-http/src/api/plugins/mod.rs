//! The WebAssembly plugin host the front door runs unless `WORDPERCH_RUST_PLUGINS=off` (M9, #269; on by default since
//! slice 10), and every route that reaches it (Kotlin `plugins/PluginRoutes.kt`, slice 6).
//!
//! The host is built once Kotlin has migrated the database (the first time the child answers), from the plugins folder
//! Kotlin reads too (`WORDPERCH_PLUGINS_DIR`, else `plugins` in the state folder), reconciled and then watched, with
//! the owner's registries and the server's books ([`library::Books`]) beside it. The Kotlin child then runs no plugin,
//! serves no plugin route and runs no automation round (`plugins` and `automations`), so only this host runs a plugin.
//! With the setting off nothing here is built or routed, and Kotlin keeps every plugin, route and hook.
//!
//! The routes: Admin's plugins ([`admin`]) and registries, and readers' choices ([`registries`]); plugins' endpoints
//! ([`endpoints`]); views and their actions ([`views`]); metadata suggestions ([`suggestions`]); and the reading
//! providers plugins add ([`providers`], `GET /providers`). Each answers as Kotlin's does, refusals, private headers
//! and their order included. Kotlin serves none of them meanwhile, so callers Kotlin alone resolved are resolved here
//! too: a script's key in `Authorization` is checked as Kotlin's API-key check does ([`key_refusal`]), a reader's
//! key in the reader cookie acts as its reader ([`key_reader`]), and a borrowed book opens through the lender's
//! access. When the host can't be built the request goes to Kotlin, which then has no plugin route, as Kotlin has none
//! without its own host.

mod admin;
mod endpoints;
pub(super) mod library;
mod providers;
mod registries;
mod suggestions;
mod views;

use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::de::DeserializeOwned;
use wordperch_accounts::{Error, keys, owner};
use wordperch_plugins::registry::Registries;
use wordperch_plugins::{Host, Options, Services};

use super::Api;
use super::account::{Call, Private, Stop, finish, trusted, untrusted};
use super::catalog::Reader;
use super::support::{cookie, error, failure, internal, is_json};

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";

/// The host and what the routes use beside it, once built. A failed build is tried again by the next caller.
#[derive(Debug, Default)]
pub(super) struct Held(tokio::sync::OnceCell<Plugins>);

/// The running host, the owner's registries over the same database, and the books plugins reach.
#[derive(Debug, Clone)]
pub(super) struct Plugins {
    host: Host,
    registries: Registries,
    books: Arc<library::Books>,
}

impl Api {
    /// The plugin host while the front door runs plugins, built on first use; `None` with the setting off or when it
    /// can't be built yet (the reason is logged).
    pub(super) async fn plugin_host(self: &Arc<Self>) -> Option<Host> {
        self.running_plugins().await.map(|plugins| plugins.host)
    }

    async fn running_plugins(self: &Arc<Self>) -> Option<Plugins> {
        if !self.config.runs_plugins() {
            return None;
        }
        match self.plugins.0.get_or_try_init(|| build(self)).await {
            Ok(plugins) => Some(plugins.clone()),
            Err(why) => {
                tracing::warn!("the plugin host could not be built: {why}");
                None
            }
        }
    }

    /// Stops every plugin and the folder's watch, when the server stops (Kotlin's `host.close()`). At most ten
    /// seconds: a plugin still running then is dropped with the process.
    pub(crate) async fn close_plugins(&self) {
        if let Some(plugins) = self.plugins.0.get()
            && tokio::time::timeout(Duration::from_secs(10), plugins.host.close())
                .await
                .is_err()
        {
            tracing::warn!("the plugins took more than ten seconds to stop");
        }
    }
}

async fn build(api: &Arc<Api>) -> Result<Plugins, String> {
    let store = api.store().map_err(|e| e.to_string())?;
    let books = Arc::new(library::Books::new(store.clone()));
    let mut services = Services::new(store.clone()).map_err(|e| e.to_string())?;
    services.library = books.clone();
    let registries = Registries::new(store).map_err(|failure| failure.detail)?;
    let folder = api.config.plugins.folder.clone();
    let options = Options::from_env();
    let host = tokio::task::spawn_blocking(move || Host::new(folder, services, options))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    // A plugin that fails to load is listed with its problem; the host runs the others.
    if let Err(why) = host.reconcile().await {
        tracing::warn!("the plugins folder could not be read: {why}");
    }
    host.watch();
    Ok(Plugins {
        host,
        registries,
        books,
    })
}

/// `wordperch plugins install <file> --grant <permissions>`, run while the server is stopped (the Preview's release
/// command runs it between stopping the old build and starting the new one): places a WebAssembly package in the
/// plugins folder and grants it exactly `grants`, as the owner's upload and approval would. A package already there
/// with the same digest and grants is left alone, so a plugin the owner turned off stays off; an upgrade keeps the
/// owner's grants, so it is approved only when they differ. A JVM plugin of the same id stays in the folder for a
/// rollback. `None` when the front door doesn't run plugins, so there is nothing to install into.
///
/// # Errors
///
/// The database or folder can't be opened, the package isn't one this host runs, or `grants` aren't exactly the
/// permissions it requests.
pub async fn install_stopped(
    config: &super::ApiConfig,
    bytes: Vec<u8>,
    grants: &[String],
) -> Result<Option<String>, String> {
    if !config.runs_plugins() {
        return Ok(None);
    }
    let store = wordperch_store::Store::open(config.state.join(wordperch_store::DATABASE_FILE))
        .map_err(|e| format!("the database: {e}"))?;
    let services = Services::new(Arc::new(store)).map_err(|e| e.to_string())?;
    let folder = config.plugins.folder.clone();
    let host = tokio::task::spawn_blocking(move || Host::new(folder, services, Options::from_env()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let installed = place(&host, bytes.into(), grants).await;
    host.close().await;
    let info = installed.map_err(|e| e.to_string())?;
    let status = serde_json::to_value(info.status).map_err(|e| e.to_string())?;
    Ok(Some(format!(
        "plugin {} {} is {}",
        info.id,
        info.version,
        status.as_str().unwrap_or_default()
    )))
}

async fn place(
    host: &Host,
    bytes: Arc<[u8]>,
    grants: &[String],
) -> Result<wordperch_api::types::PluginInfo, wordperch_plugins::HostError> {
    host.reconcile().await?;
    let package = host.inspect(bytes.clone()).await?;
    let id = package.manifest.id.clone();
    let wanted: std::collections::BTreeSet<&str> = grants.iter().map(String::as_str).collect();
    let granted = |info: &wordperch_api::types::PluginInfo| {
        info.granted
            .iter()
            .flatten()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>()
            == wanted
    };
    if let Some(info) = host.info(&id)?
        && info.sha256.as_deref() == Some(package.sha256.as_str())
        && granted(&info)
    {
        return Ok(info);
    }
    let info = host.install(bytes).await?;
    if granted(&info) {
        return Ok(info);
    }
    host.approve(&id, grants).await
}

/// Builds the host as soon as the Kotlin child answers, so plugins' schedules run from the start.
pub(super) fn start(api: &Arc<Api>) {
    if !api.config.runs_plugins() {
        return;
    }
    let api = api.clone();
    tokio::spawn(async move {
        let mut ready = api.upstream.ready_signal();
        if ready.wait_for(|ready| *ready).await.is_ok() {
            api.plugin_host().await;
        }
    });
}

/// A plugin route, with its path parameters.
#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Install,
    Approve(String),
    Enable(String),
    Disable(String),
    Settings(String),
    Uninstall(String),
    Registries,
    AddRegistry,
    RemoveRegistry(String),
    Listing(String),
    InstallFrom(String),
    Mine,
    Choose(String),
    /// `/plugins/{id}/api/{path...}`: the path's segments, decoded.
    Endpoint(String, Vec<String>),
    Views,
    Act(String, String),
    Suggestions(String),
    Providers,
}

/// `local` is the path after `/api/v2/`. `GET /providers` stays Kotlin's while a local model keeps Intelligence
/// there (`local_model`), since Kotlin lists that model with the plugins' assistants.
pub(super) fn route(method: &Method, local: &str, local_model: bool) -> Option<Route> {
    if let Some(rest) = local.strip_prefix("plugins/") {
        return endpoint_route(method, rest);
    }
    if let Some(rest) = local.strip_prefix("admin/plugins") {
        return admin_route(method, rest);
    }
    if let Some(rest) = local.strip_prefix("admin/plugin-registries") {
        return registry_route(method, rest);
    }
    match (method, local) {
        (&Method::GET, "me/plugins") => Some(Route::Mine),
        (&Method::PUT, mine) if mine.starts_with("me/plugins/") => {
            Some(Route::Choose(super::segment(mine.strip_prefix("me/plugins/")?)?))
        }
        (&Method::GET, "plugin-views") => Some(Route::Views),
        (&Method::POST, action) if action.starts_with("plugin-views/") => {
            let rest = action.strip_prefix("plugin-views/")?.strip_suffix("/actions")?;
            let (id, view) = rest.split_once('/')?;
            Some(Route::Act(super::segment(id)?, super::segment(view)?))
        }
        (&Method::GET, books) if books.starts_with("books/") && books.ends_with("/suggestions") => {
            let id = books.strip_prefix("books/")?.strip_suffix("/suggestions")?;
            Some(Route::Suggestions(super::segment(id)?))
        }
        (&Method::GET, "providers") if !local_model => Some(Route::Providers),
        _ => None,
    }
}

fn admin_route(method: &Method, rest: &str) -> Option<Route> {
    if rest.is_empty() {
        return match *method {
            Method::GET => Some(Route::List),
            Method::POST => Some(Route::Install),
            _ => None,
        };
    }
    let rest = rest.strip_prefix('/')?;
    let (id, action) = rest.split_once('/').unwrap_or((rest, ""));
    let id = super::segment(id)?;
    Some(match (method, action) {
        (&Method::DELETE, "") => Route::Uninstall(id),
        (&Method::POST, "approve") => Route::Approve(id),
        (&Method::POST, "enable") => Route::Enable(id),
        (&Method::POST, "disable") => Route::Disable(id),
        (&Method::PUT, "settings") => Route::Settings(id),
        _ => return None,
    })
}

fn registry_route(method: &Method, rest: &str) -> Option<Route> {
    if rest.is_empty() {
        return match *method {
            Method::GET => Some(Route::Registries),
            Method::POST => Some(Route::AddRegistry),
            _ => None,
        };
    }
    let rest = rest.strip_prefix('/')?;
    let (id, action) = rest.split_once('/').unwrap_or((rest, ""));
    let id = super::segment(id)?;
    Some(match (method, action) {
        (&Method::DELETE, "") => Route::RemoveRegistry(id),
        (&Method::GET, "listing") => Route::Listing(id),
        (&Method::POST, "install") => Route::InstallFrom(id),
        _ => return None,
    })
}

/// `{id}/api/{path...}` for the four methods Kotlin routes. Ktor's tail drops empty segments, and matches none.
fn endpoint_route(method: &Method, rest: &str) -> Option<Route> {
    if ![Method::GET, Method::POST, Method::PUT, Method::DELETE].contains(method) {
        return None;
    }
    let (id, tail) = rest.split_once('/')?;
    let tail = tail.strip_prefix("api")?;
    if !tail.is_empty() && !tail.starts_with('/') {
        return None;
    }
    let segments = tail
        .split('/')
        .filter(|s| !s.is_empty())
        .map(super::segment)
        .collect::<Option<Vec<_>>>()?;
    Some(Route::Endpoint(super::segment(id)?, segments))
}

pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    if let Some(key) = Key::of(&request) {
        return Ok(key_refusal(api, key).await);
    }
    let Some(plugins) = api.running_plugins().await else {
        return Err(request);
    };
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => admin::list(api, &plugins, &call.parts).await,
        Route::Install => admin::install(api, &plugins, &mut call).await,
        Route::Approve(id) => admin::approve(api, &plugins, &mut call, id).await,
        Route::Enable(id) => admin::enable(api, &plugins, &call.parts, id, true).await,
        Route::Disable(id) => admin::enable(api, &plugins, &call.parts, id, false).await,
        Route::Settings(id) => admin::settings(api, &plugins, &mut call, id).await,
        Route::Uninstall(id) => admin::uninstall(api, &plugins, &call.parts, id).await,
        Route::Registries => registries::list(api, &plugins, &call.parts).await,
        Route::AddRegistry => registries::add(api, &plugins, &mut call).await,
        Route::RemoveRegistry(id) => registries::remove(api, &plugins, &call.parts, id).await,
        Route::Listing(id) => registries::listing(api, &plugins, &call.parts, id).await,
        Route::InstallFrom(id) => registries::install(api, &plugins, &mut call, id).await,
        Route::Mine => registries::mine(api, &plugins, &call.parts).await,
        Route::Choose(id) => registries::choose(api, &plugins, &mut call, id).await,
        Route::Endpoint(id, path) => endpoints::serve(api, &plugins, &mut call, id, path).await,
        Route::Views => views::list(api, &plugins, &call.parts).await,
        Route::Act(id, view) => views::act(api, &plugins, &mut call, id, view).await,
        Route::Suggestions(book) => suggestions::serve(api, &plugins, &call.parts, book).await,
        Route::Providers => providers::serve(api, &plugins, &call.parts).await,
    };
    // Kotlin makes a reply private only once it is made; a failure before that (`StatusPages`) isn't.
    finish(call, Private::After, result)
}

/// A script key in a request's first `Authorization`, with what its use log records of the request.
struct Key {
    token: String,
    method: String,
    path: String,
}

impl Key {
    fn of(request: &Request) -> Option<Self> {
        let header = request.headers().get(AUTHORIZATION)?.to_str().ok()?;
        Some(Self {
            token: keys::bearer(header)?.to_owned(),
            method: request.method().as_str().to_owned(),
            path: request.uri().path().to_owned(),
        })
    }
}

/// Kotlin's `enforceApiKeys` on a plugin route, which runs before any route: a request whose first `Authorization`
/// is a script key in form (`ApiKeys.bearer`) gets 401 `api_key_invalid` when the key isn't live, else 403
/// `api_key_scope`, since no key may call a plugin route (`ApiRoutes`), and that refusal goes to the key's use log.
/// Any other `Authorization` is left alone, as Kotlin leaves it, and the route answers as without one.
async fn key_refusal(api: &Arc<Api>, key: Key) -> Response {
    let Key { token, method, path } = key;
    let checked = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_accounts::now();
                let connection = wordperch_accounts::reader::active_connection(tx)?;
                let access = keys::authenticate(tx, &token, connection.as_deref(), now, true)?;
                if let Some(access) = &access {
                    keys::log_use(tx, access, &method, &path, StatusCode::FORBIDDEN.as_u16(), now)?;
                }
                Ok(access.is_some())
            })
        })
        .await;
    match checked {
        Ok(false) => error(StatusCode::UNAUTHORIZED, "api_key_invalid"),
        Ok(true) => error(StatusCode::FORBIDDEN, "api_key_scope"),
        Err(e) => failure(&e),
    }
}

/// Who a plugin request comes from (Kotlin `caller()`).
#[derive(Clone)]
pub(super) enum Who {
    Owner,
    /// A reader, or the reader a paired TV acts for (D4).
    Reader {
        reader: Box<Reader>,
    },
}

impl Who {
    /// The caller as the host keys instances and requests: a TV acts as its reader.
    fn plugin(&self) -> wordperch_plugins::Caller {
        match self {
            Self::Owner => wordperch_plugins::Caller::Owner,
            Self::Reader { reader, .. } => wordperch_plugins::Caller::Reader(reader.grant.id.clone()),
        }
    }

    fn reader(&self) -> Option<&str> {
        match self {
            Self::Owner => None,
            Self::Reader { reader, .. } => Some(&reader.grant.id),
        }
    }

    /// Which plugins may serve this caller (`registries.gate(caller)`).
    async fn gate(&self, plugins: &Plugins) -> Result<wordperch_plugins::registry::Gate, Stop> {
        let registries = plugins.registries.clone();
        let (owner, reader) = (matches!(self, Self::Owner), self.reader().map(str::to_owned));
        blocking(move || registries.gate(owner, reader.as_deref())).await
    }
}

/// Kotlin's `caller()`: the owner cookie's owner, else a reader's session (or a reader's key in the cookie) or a TV's;
/// nobody gets 401 `sign_in_required`, as does any caller while no library is served.
pub(super) async fn caller(api: &Arc<Api>, parts: &Parts) -> Result<Who, Stop> {
    if owner_signed_in(api, parts).await? {
        return Ok(Who::Owner);
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let tv = cookie(&parts.headers, DISPLAY_COOKIE).map(str::to_owned);
    if token.is_none() && tv.is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required"))),
        Some(true) => {}
    }
    // A reader's own session (or key) comes first; a TV acts for its reader (D4).
    let reader = match token {
        Some(token) => cookie_reader(api, Some(token)).await?,
        None => super::catalog::reader(api, tv, true).await?,
    };
    Ok(Who::Reader {
        reader: Box::new(reader),
    })
}

/// Kotlin's `active()` then the reader cookie, for the routes that take a reader's own cookie only: the library must
/// be served (503 `reader_unavailable`).
async fn reader_token(api: &Arc<Api>, parts: &Parts) -> Result<Option<String>, Stop> {
    match api.library_served().await {
        None => Err(Stop::Forward),
        Some(false) => Err(Stop::Fail(Error::Failure("reader_unavailable"))),
        Some(true) => Ok(cookie(&parts.headers, READER_COOKIE).map(str::to_owned)),
    }
}

/// Kotlin's `grant(token)` for a reader cookie: the reader's session, or a reader's API key in the cookie. Kotlin
/// serves no plugin route while the front door runs plugins, so a key is resolved here rather than handed back.
async fn cookie_reader(api: &Arc<Api>, token: Option<String>) -> Result<Reader, Stop> {
    match token {
        Some(token) if keys::token_shaped(&token) => key_reader(api, token).await,
        token => super::catalog::reader(api, token, false).await,
    }
}

/// The reader a reader's key in the cookie acts as ([`key_reader`]), for the automation routes while the front door
/// runs plugins.
pub(super) async fn key_principal(api: &Arc<Api>, token: String) -> Result<String, Stop> {
    key_reader(api, token).await.map(|reader| reader.grant.id)
}

/// Kotlin's `keyGrant`: a live reader's key acts as its reader the way background work finds them
/// (`grantForSchedule`), limited to the key's libraries; anything else is 401 `sign_in_required`. The key's last use
/// isn't written (`touch = false`), and a key in a cookie is never logged.
async fn key_reader(api: &Arc<Api>, token: String) -> Result<Reader, Stop> {
    let access = api
        .db(move |store| {
            store.read(|db| {
                let connection = wordperch_accounts::reader::active_connection(db)?;
                keys::authenticate(db, &token, connection.as_deref(), wordperch_accounts::now(), false)
            })
        })
        .await?;
    let Some(keys::Access {
        principal: Some(principal),
        libraries,
        ..
    }) = access
    else {
        return Err(Stop::Fail(Error::Failure("sign_in_required")));
    };
    let mut reader = super::catalog::scheduled(api, &principal).await?;
    reader.key_libraries = libraries;
    Ok(reader)
}

async fn owner_signed_in(api: &Arc<Api>, parts: &Parts) -> Result<bool, Stop> {
    let token = cookie(&parts.headers, super::keys::OWNER_COOKIE).map(str::to_owned);
    Ok(api
        .db(move |store| store.read(|db| owner::for_session(db, token.as_deref(), wordperch_accounts::now())))
        .await?
        .is_some())
}

/// Kotlin's `ownerOnly`: the owner cookie, else 403 `owner_required`.
async fn owner_only(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if owner_signed_in(api, parts).await? {
        Ok(())
    } else {
        Err(Stop::Reply(error(StatusCode::FORBIDDEN, "owner_required")))
    }
}

/// Kotlin's `sourceOwner` for a browser: a trusted Origin, then the owner cookie. An owner's bearer key never gets
/// here: no key may call a plugin route ([`key_refusal`]).
async fn source_owner(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_only(api, parts).await
}

/// Kotlin's `trustedMutation` for a browser: a trusted Origin, else 403 `untrusted_origin`.
fn trusted_mutation(api: &Api, parts: &Parts) -> Result<(), Stop> {
    if trusted(api, parts) { Ok(()) } else { Err(untrusted()) }
}

/// Kotlin's `sourceRequest<T>(code, maximum)` in full, since Kotlin serves no plugin route to hand a request back to:
/// JSON only (415 `expected_json`), at most `maximum` bytes (413), UTF-8 (else Java's 500), then read as strictly as
/// Kotlin's `Json` (no unknown keys, nothing missing), else 400 with `code`.
async fn source_request<T: DeserializeOwned>(call: &mut Call, code: &str, maximum: usize) -> Result<T, Stop> {
    let text = source_text(call, maximum).await?;
    serde_json::from_str(&text).map_err(|_| Stop::Reply(error(StatusCode::BAD_REQUEST, code)))
}

async fn source_text(call: &mut Call, maximum: usize) -> Result<String, Stop> {
    if !is_json(&call.parts.headers) {
        return Err(Stop::Reply(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_json")));
    }
    let bytes = match to_bytes(std::mem::replace(&mut call.body, Body::empty()), maximum + 1).await {
        Ok(bytes) if bytes.len() <= maximum => bytes,
        _ => return Err(Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large"))),
    };
    String::from_utf8(bytes.to_vec()).map_err(|e| {
        let length = e.utf8_error().error_len().unwrap_or(1);
        Stop::Reply(internal(&format!("Input length = {length}")))
    })
}

/// Runs registry or host work that reads or writes the database on a blocking thread.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, wordperch_plugins::registry::Error> + Send + 'static,
) -> Result<T, Stop> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the request's database work failed")))?
        .map_err(registries::refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(method: &Method, local: &str) -> Option<String> {
        route(method, local, false).map(|route| format!("{route:?}"))
    }

    #[test]
    fn every_plugin_route_is_kotlins_path() {
        let cases = [
            (Method::GET, "admin/plugins", "List"),
            (Method::POST, "admin/plugins", "Install"),
            (Method::POST, "admin/plugins/a.b/approve", r#"Approve("a.b")"#),
            (Method::POST, "admin/plugins/a.b/disable", r#"Disable("a.b")"#),
            (Method::PUT, "admin/plugins/a.b/settings", r#"Settings("a.b")"#),
            (Method::DELETE, "admin/plugins/a%2Eb", r#"Uninstall("a.b")"#),
            (Method::GET, "admin/plugin-registries", "Registries"),
            (Method::DELETE, "admin/plugin-registries/r", r#"RemoveRegistry("r")"#),
            (Method::GET, "admin/plugin-registries/r/listing", r#"Listing("r")"#),
            (Method::POST, "admin/plugin-registries/r/install", r#"InstallFrom("r")"#),
            (Method::GET, "me/plugins", "Mine"),
            (Method::PUT, "me/plugins/p", r#"Choose("p")"#),
            (
                Method::GET,
                "plugins/p/api/hello/Ada%20L",
                r#"Endpoint("p", ["hello", "Ada L"])"#,
            ),
            (Method::DELETE, "plugins/p/api", r#"Endpoint("p", [])"#),
            (Method::GET, "plugin-views", "Views"),
            (Method::POST, "plugin-views/p/v/actions", r#"Act("p", "v")"#),
            (Method::GET, "books/b1/suggestions", r#"Suggestions("b1")"#),
            (Method::GET, "providers", "Providers"),
        ];
        for (method, local, expected) in cases {
            assert_eq!(parsed(&method, local).as_deref(), Some(expected), "{local}");
        }
        for (method, local) in [
            (Method::PATCH, "plugins/p/api/x"),
            (Method::GET, "plugins/p/apix"),
            (Method::PUT, "admin/plugins"),
            (Method::GET, "admin/plugins/a/approve"),
            (Method::POST, "admin/plugins/a/b/approve"),
            (Method::GET, "plugin-views/p/v/actions"),
            (Method::POST, "plugin-views/p/actions"),
            (Method::GET, "books//suggestions"),
            (Method::GET, "me/plugins/p"),
        ] {
            assert_eq!(parsed(&method, local), None, "{local}");
        }
        // A local model keeps `/providers` Kotlin's, which lists it beside plugins' assistants.
        assert!(route(&Method::GET, "providers", true).is_none());
    }
}
