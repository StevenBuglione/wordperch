mod admin;
mod endpoints;
mod folders;
pub(super) mod library;
mod providers;
pub(super) mod registries;
mod suggestions;
mod views;

pub(super) use admin::host_failure;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::owner::Owner as _;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::de::DeserializeOwned;
use wordperch_plugins_api::host::{Host as _, HostError};
use wordperch_plugins_api::library::{Caller, Library};
use wordperch_plugins_api::market::Market as _;
use wordperch_plugins_api::registry::{self, Gate, Registries as _};
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, trusted, untrusted};
use super::catalog::Reader;
use super::support::{cookie, error, internal, is_json};
use crate::Services;

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";

#[derive(Debug)]
pub(super) struct Held<S: Services>(tokio::sync::OnceCell<Plugins<S>>);

impl<S: Services> Default for Held<S> {
    fn default() -> Self {
        Self(tokio::sync::OnceCell::new())
    }
}

#[derive(Debug)]
pub(super) struct Plugins<S: Services> {
    pub(super) host: S::PluginHost,
    pub(super) registries: S::PluginRegistries,
    pub(super) market: S::PluginMarket,
    books: Arc<library::Books>,
}

impl<S: Services> Clone for Plugins<S> {
    fn clone(&self) -> Self {
        Self {
            host: self.host.clone(),
            registries: self.registries.clone(),
            market: self.market.clone(),
            books: Arc::clone(&self.books),
        }
    }
}

impl<S: Services> Api<S> {
    pub(super) async fn plugin_host(self: &Arc<Self>) -> Option<S::PluginHost> {
        self.running_plugins().await.map(|plugins| plugins.host)
    }

    pub(super) async fn plugin_market(self: &Arc<Self>) -> Option<S::PluginMarket> {
        self.running_plugins().await.map(|plugins| plugins.market)
    }

    pub(super) async fn running_plugins(self: &Arc<Self>) -> Option<Plugins<S>> {
        match self.plugins.0.get_or_try_init(|| Box::pin(build(self))).await {
            Ok(plugins) => Some(plugins.clone()),
            Err(why) => {
                tracing::warn!("the plugin host could not be built: {why}");
                None
            }
        }
    }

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

async fn build<S: Services>(api: &Arc<Api<S>>) -> Result<Plugins<S>, String> {
    let store = api.store().map_err(|e| e.to_string())?;
    let books = Arc::new(library::Books::new::<S>(Arc::clone(&store)));
    let library: Arc<dyn Library> = Arc::<library::Books>::clone(&books);
    let services = S::PluginHost::services(Arc::clone(&store), Some(library), api.config.shared.clone())?;
    let registries = S::PluginRegistries::new(Arc::clone(&store)).map_err(|failure| failure.detail)?;
    let folder = api.config.plugins.folder.clone();
    let host = tokio::task::spawn_blocking(move || S::PluginHost::open(folder, services))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let shelf = api.config.plugins.shelf.clone();
    let market = S::PluginMarket::new(store, host.clone(), registries.clone(), shelf);
    if let Err(why) = host.reconcile().await {
        tracing::warn!("the plugins folder could not be read: {why}");
    }
    host.watch();
    super::marketplace::adopt(api, &market).await;
    Ok(Plugins {
        host,
        registries,
        market,
        books,
    })
}

pub(super) async fn speakers<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
) -> Result<Vec<wordperch_plugins_api::host::PluginSpeaker>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let (registries, reader) = (plugins.registries.clone(), reader.to_owned());
    let gate = blocking(move || registries.gate(false, Some(&reader))).await?;
    let mut speakers = plugins.host.speakers();
    speakers.retain(|speaker| gate.serves(&speaker.id));
    Ok(speakers)
}

pub(super) async fn music<S: Services>(
    api: &Arc<Api<S>>,
    reader: Option<&str>,
) -> Result<Vec<wordperch_plugins_api::host::PluginPlayer>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let mut players = plugins.host.music(reader.unwrap_or_default());
    let (registries, reader) = (plugins.registries.clone(), reader.map(str::to_owned));
    let gate = blocking(move || registries.gate(reader.is_none(), reader.as_deref())).await?;
    players.retain(|player| gate.serves(&player.id));
    Ok(players)
}

pub(super) async fn folders<S: Services>(
    api: &Arc<Api<S>>,
    id: &str,
) -> Result<Option<wordperch_contract::types::PluginFolders>, Stop> {
    match api.running_plugins().await {
        Some(plugins) => folders::of(&plugins, id).await,
        None => Ok(None),
    }
}

pub(super) async fn voices<S: Services>(
    api: &Arc<Api<S>>,
    reader: Option<&str>,
) -> Result<Vec<wordperch_plugins_api::host::Plugged>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let (registries, reader) = (plugins.registries.clone(), reader.map(str::to_owned));
    let gate = blocking(move || registries.gate(reader.is_none(), reader.as_deref())).await?;
    let mut voices = plugins.host.voices();
    voices.retain(|voice| gate.serves(&voice.plugin));
    Ok(voices)
}

pub(super) async fn voice_format<S: Services>(api: &Arc<Api<S>>) -> Option<wordperch_plugins_api::host::VoiceFormat> {
    api.running_plugins().await?.host.voice_format().await
}

pub async fn install_stopped<S: Services>(
    config: &super::ApiConfig,
    bytes: Vec<u8>,
    grants: &[String],
) -> Result<String, String> {
    let store = wordperch_store::Store::open(config.state.join(wordperch_store::DATABASE_FILE))
        .map_err(|e| format!("the database: {e}"))?;
    let services = S::PluginHost::services(Arc::new(store), None, config.shared.clone())?;
    let folder = config.plugins.folder.clone();
    let host = tokio::task::spawn_blocking(move || S::PluginHost::open(folder, services))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let installed = place::<S>(&host, bytes.into(), grants).await;
    host.close().await;
    let info = installed.map_err(|e| e.to_string())?;
    let status = serde_json::to_value(info.status).map_err(|e| e.to_string())?;
    Ok(format!(
        "plugin {} {} is {}",
        info.id,
        info.version,
        status.as_str().unwrap_or_default()
    ))
}

async fn place<S: Services>(
    host: &S::PluginHost,
    bytes: Arc<[u8]>,
    grants: &[String],
) -> Result<wordperch_contract::types::PluginInfo, HostError<Error>> {
    host.reconcile().await?;
    let package = host.inspect(Arc::clone(&bytes)).await?;
    let id = package.id.clone();
    let wanted: std::collections::BTreeSet<&str> = grants.iter().map(String::as_str).collect();
    let granted = |info: &wordperch_contract::types::PluginInfo| {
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

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        api.plugin_host().await;
    });
}

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Install,
    Developer,
    Approve(String),
    Enable(String),
    Disable(String),
    Settings(String),
    Uninstall(String),
    Folders(String, folders::Ask),
    Registries,
    AddRegistry,
    RemoveRegistry(String),
    Listing(String),
    InstallFrom(String),
    Mine,
    Choose(String),
    Endpoint(String, Vec<String>),
    Views,
    Act(String, String),
    Suggestions(String),
    Providers,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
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
        (&Method::PUT, "admin/plugin-developer") => Some(Route::Developer),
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
        (&Method::GET, "providers") => Some(Route::Providers),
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
        (&Method::GET, "folders") => Route::Folders(id, folders::Ask::List),
        (&Method::POST, "folders") => Route::Folders(id, folders::Ask::Add),
        (&Method::POST, "look") => Route::Folders(id, folders::Ask::Look),
        (&Method::DELETE, folder) => {
            let folder = super::segment(folder.strip_prefix("folders/")?)?;
            Route::Folders(id, folders::Ask::Remove(folder))
        }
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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(axum::response::IntoResponse::into_response(StatusCode::NOT_FOUND));
    };
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    Ok(finish(Private::After, dispatch(api, &plugins, &mut call, route).await))
}

async fn dispatch<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    route: Route,
) -> Result<Response, Stop> {
    match route {
        Route::List => admin::list(api, plugins, &call.parts).await,
        Route::Install => admin::install(api, plugins, call).await,
        Route::Developer => admin::developer(api, plugins, call).await,
        Route::Approve(id) => admin::approve(api, plugins, call, id).await,
        Route::Enable(id) => admin::enable(api, plugins, &call.parts, id, true).await,
        Route::Disable(id) => admin::enable(api, plugins, &call.parts, id, false).await,
        Route::Settings(id) => admin::settings(api, plugins, call, id).await,
        Route::Uninstall(id) => admin::uninstall(api, plugins, &call.parts, id).await,
        Route::Folders(id, ask) => folders::serve(api, plugins, call, id, ask).await,
        Route::Registries => registries::list(api, plugins, &call.parts).await,
        Route::AddRegistry => registries::add(api, plugins, call).await,
        Route::RemoveRegistry(id) => registries::remove(api, plugins, &call.parts, id).await,
        Route::Listing(id) => registries::listing(api, plugins, &call.parts, id).await,
        Route::InstallFrom(id) => registries::install(api, plugins, call, id).await,
        Route::Mine => registries::mine(api, plugins, &call.parts).await,
        Route::Choose(id) => registries::choose(api, plugins, call, id).await,
        route @ (Route::Endpoint(..) | Route::Views | Route::Act(..) | Route::Suggestions(_) | Route::Providers) => {
            extension(api, plugins, call, route).await
        }
    }
}

async fn extension<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    route: Route,
) -> Result<Response, Stop> {
    match route {
        Route::Endpoint(id, path) => endpoints::serve(api, plugins, call, id, path).await,
        Route::Views => views::list(api, plugins, &call.parts).await,
        Route::Act(id, view) => views::act(api, plugins, call, id, view).await,
        Route::Suggestions(book) => suggestions::serve(api, plugins, &call.parts, book).await,
        Route::Providers => providers::serve(api, plugins, &call.parts).await,
        Route::List
        | Route::Install
        | Route::Developer
        | Route::Approve(_)
        | Route::Enable(_)
        | Route::Disable(_)
        | Route::Settings(_)
        | Route::Uninstall(_)
        | Route::Folders(..)
        | Route::Registries
        | Route::AddRegistry
        | Route::RemoveRegistry(_)
        | Route::Listing(_)
        | Route::InstallFrom(_)
        | Route::Mine
        | Route::Choose(_) => Err(super::account::misrouted()),
    }
}

#[derive(Clone)]
pub(super) enum Who {
    Owner,
    Reader { reader: Box<Reader> },
}

impl Who {
    fn plugin(&self) -> Caller {
        match self {
            Self::Owner => Caller::Owner,
            Self::Reader { reader, .. } => Caller::Reader(reader.grant.id.clone()),
        }
    }

    fn reader(&self) -> Option<&str> {
        match self {
            Self::Owner => None,
            Self::Reader { reader, .. } => Some(&reader.grant.id),
        }
    }

    async fn gate<S: Services>(&self, plugins: &Plugins<S>) -> Result<Gate, Stop> {
        let registries = plugins.registries.clone();
        let (owner, reader) = (matches!(self, Self::Owner), self.reader().map(str::to_owned));
        blocking(move || registries.gate(owner, reader.as_deref())).await
    }
}

pub(super) async fn caller<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Who, Stop> {
    if owner_signed_in(api, parts).await? {
        return Ok(Who::Owner);
    }
    signed_in_reader(api, parts).await
}

async fn signed_in_reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Who, Stop> {
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let tv = cookie(&parts.headers, DISPLAY_COOKIE).map(str::to_owned);
    if token.is_none() && tv.is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    if !api.serves_library().await {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    let reader = match token {
        Some(token) => cookie_reader(api, Some(token)).await?,
        None => super::catalog::reader(api, tv, true).await?,
    };
    Ok(Who::Reader {
        reader: Box::new(reader),
    })
}

async fn reader_token<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Option<String>, Stop> {
    if api.serves_library().await {
        Ok(cookie(&parts.headers, READER_COOKIE).map(str::to_owned))
    } else {
        Err(Stop::Fail(Error::Failure("reader_unavailable")))
    }
}

async fn cookie_reader<S: Services>(api: &Arc<Api<S>>, token: Option<String>) -> Result<Reader, Stop> {
    super::catalog::reader(api, token, false).await
}

async fn owner_signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<bool, Stop> {
    let token = cookie(&parts.headers, super::keys::OWNER_COOKIE).map(str::to_owned);
    Ok(api
        .db(move |store| store.read(|db| S::AccountsOwner::for_session(db, token.as_deref(), wordperch_store::now())))
        .await?
        .is_some())
}

pub(super) async fn owner_only<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(), Stop> {
    if owner_signed_in(api, parts).await? {
        Ok(())
    } else {
        Err(Stop::Reply(error(StatusCode::FORBIDDEN, "owner_required")))
    }
}

pub(super) async fn source_owner<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_only(api, parts).await
}

fn trusted_mutation<S: Services>(api: &Api<S>, parts: &Parts) -> Result<(), Stop> {
    if trusted(api, parts) { Ok(()) } else { Err(untrusted()) }
}

pub(super) async fn source_request<T: DeserializeOwned>(
    call: &mut Call,
    code: &str,
    maximum: usize,
) -> Result<T, Stop> {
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

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, registry::Error<Error>> + Send + 'static,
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
        route(method, local).map(|route| format!("{route:?}"))
    }

    #[test]
    fn every_plugin_route_has_its_path() {
        let cases = [
            (Method::GET, "admin/plugins", "List"),
            (Method::POST, "admin/plugins", "Install"),
            (Method::POST, "admin/plugins/a.b/approve", r#"Approve("a.b")"#),
            (Method::POST, "admin/plugins/a.b/disable", r#"Disable("a.b")"#),
            (Method::PUT, "admin/plugins/a.b/settings", r#"Settings("a.b")"#),
            (Method::DELETE, "admin/plugins/a%2Eb", r#"Uninstall("a.b")"#),
            (Method::PUT, "admin/plugin-developer", "Developer"),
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
        assert!(matches!(route(&Method::GET, "providers"), Some(Route::Providers)));
    }
}
