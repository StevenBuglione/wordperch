pub(super) mod connected;
mod projects;
pub(super) mod space;
mod threads;

use crate::hosts::{ReaderAccounts, Threads};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::household::Household as _;
use wordperch_intelligence_api::catalog::{Favorites, OpenRouterList as _};
use wordperch_intelligence_api::preferences::PreferencesCalls as _;
use wordperch_intelligence_api::tasks::store::{StoreCalls as _, Subscription as _, Tasks as _};
use wordperch_intelligence_api::threads::{ReaderAccounts as _, Threads as _, ThreadsCalls as _};
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::routes::AccountRoute as _;

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, id_in, no_content, token, trusted, untrusted};
use super::support::private;
use crate::Services;
use crate::api::access::Token;
use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use space::{correct_route, forget_all_route, forget_route, space_route};
use threads::{change_route, create_route, delete_route, send_route, stop_route, thread_route, threads_route};
use tokio::io::AsyncWriteExt as _;
use wordperch_intelligence_api::catalog;
use wordperch_intelligence_api::tasks::model::{Event, ModelChoice};
use wordperch_intelligence_api::tasks::wire::{self, Mode, Wire};
use wordperch_providers_api::AccountStatus;
use wordperch_store::Error;

const PING: Duration = Duration::from_secs(25);
const GLANCE: Duration = Duration::from_secs(1);
const BEHIND: usize = 256;

#[derive(Debug, Clone)]
pub(super) enum SpaceRoute {
    Read { book: String },
    ForgetAll { book: String },
    Correct { id: String },
    Forget { id: String },
    Project(projects::ProjectRoute),
}

#[derive(Debug, Clone)]
pub(super) enum Route {
    Tasks { display: bool },
    Events { display: bool },
    Task { id: String, display: bool },
    Cancel { id: String, display: bool },
    Retry { id: String },
    Threads { display: bool },
    Create { display: bool },
    Models { display: bool },
    Ready,
    Favorites { display: bool },
    Thread { id: String, display: bool },
    Change { id: String, display: bool },
    Delete { id: String, display: bool },
    Stop { id: String, display: bool },
    Send { id: String, display: bool },
    Space(SpaceRoute),
    Admin,
    AdminCancel { id: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local.strip_prefix("admin/ai/tasks")) {
        (&Method::GET, Some("")) => return Some(Route::Admin),
        (&Method::POST, Some(rest)) => {
            let task = rest.strip_prefix('/')?.strip_suffix("/cancel")?;
            return Some(Route::AdminCancel {
                id: super::segment(task)?,
            });
        }
        (_, Some(_)) => return None,
        _ => {}
    }
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let rest = rest.strip_prefix("me/ai/")?;
    let id = |raw: &str| super::segment(raw);
    Some(match (method, rest) {
        (&Method::GET, "tasks") => Route::Tasks { display },
        (&Method::GET, "tasks/events") => Route::Events { display },
        (&Method::GET, "threads") => Route::Threads { display },
        (&Method::POST, "threads") => Route::Create { display },
        (&Method::GET, "models") => Route::Models { display },
        (&Method::POST, "ready") if !display => Route::Ready,
        (&Method::PUT, "models/favorites") => Route::Favorites { display },
        (method, rest) if !display && rest.starts_with("books/") => {
            let (book, part) = rest.strip_prefix("books/")?.split_once('/')?;
            let book = id(book)?;
            match (method, part) {
                (&Method::GET, "space") => Route::Space(SpaceRoute::Read { book }),
                (&Method::DELETE, "known") => Route::Space(SpaceRoute::ForgetAll { book }),
                _ => return None,
            }
        }
        (method, rest) if !display && rest.starts_with("projects") => Route::Space(SpaceRoute::Project(
            projects::route(method, rest.strip_prefix("projects")?)?,
        )),
        (method, rest) if !display && rest.starts_with("known/") => {
            let id = id(rest.strip_prefix("known/")?)?;
            match *method {
                Method::PATCH => Route::Space(SpaceRoute::Correct { id }),
                Method::DELETE => Route::Space(SpaceRoute::Forget { id }),
                _ => return None,
            }
        }
        (method, rest) if rest.starts_with("tasks/") => {
            let path = rest.strip_prefix("tasks/")?;
            match (method, path.split_once('/')) {
                (&Method::GET, None) => Route::Task { id: id(path)?, display },
                (&Method::POST, Some((task, "cancel"))) => Route::Cancel { id: id(task)?, display },
                (&Method::POST, Some((task, "retry"))) if !display => Route::Retry { id: id(task)? },
                _ => return None,
            }
        }
        (method, rest) if rest.starts_with("threads/") => thread_part(method, rest.strip_prefix("threads/")?, display)?,
        _ => return None,
    })
}

fn thread_part(method: &Method, path: &str, display: bool) -> Option<Route> {
    let id = |raw: &str| super::segment(raw);
    Some(match (method, path.split_once('/')) {
        (&Method::GET, None) => Route::Thread { id: id(path)?, display },
        (&Method::PATCH, None) => Route::Change { id: id(path)?, display },
        (&Method::DELETE, None) => Route::Delete { id: id(path)?, display },
        (&Method::POST, Some((thread, "stop"))) => Route::Stop {
            id: id(thread)?,
            display,
        },
        (&Method::POST, Some((thread, "messages"))) => Route::Send {
            id: id(thread)?,
            display,
        },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let ndjson_only = ndjson_only(&call.parts);
    let result = match route {
        Route::Tasks { display } => tasks_route(api, &call.parts, display).await,
        Route::Events { display } => events_route(api, &call.parts, display).await,
        Route::Task { id, display } => task_route(api, &call.parts, id, display).await,
        Route::Cancel { id, display } => cancel_route(api, &call.parts, id, display).await,
        Route::Retry { id } => retry_route(api, &call.parts, id).await,
        Route::Threads { display } => threads_route(api, &call.parts, display).await,
        Route::Create { display } => create_route(api, &mut call, display).await,
        Route::Models { display } => models_route(api, &call.parts, display).await,
        Route::Ready => ready_route(api, &mut call).await,
        Route::Favorites { display } => favorites_route(api, &mut call, display).await,
        Route::Thread { id, display } => thread_route(api, &call.parts, id, display).await,
        Route::Change { id, display } => change_route(api, &mut call, id, display).await,
        Route::Delete { id, display } => delete_route(api, &call.parts, id, display).await,
        Route::Stop { id, display } => stop_route(api, &call.parts, id, display).await,
        Route::Send { id, display } => send_route(api, &mut call, id, display).await,
        Route::Space(route) => serve_space(api, &mut call, route).await,
        Route::Admin => {
            let listed = admin_route(api).await;
            return Ok(finish(Private::After, listed));
        }
        Route::AdminCancel { id } => admin_cancel_route(api, &call.parts, id).await,
    };
    let reply = finish(Private::Before, result);
    Ok(if ndjson_only { refused_json(reply) } else { reply })
}

async fn serve_space<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: SpaceRoute) -> Result<Response, Stop> {
    match route {
        SpaceRoute::Read { book } => space_route(api, &call.parts, book).await,
        SpaceRoute::ForgetAll { book } => forget_all_route(api, &call.parts, book).await,
        SpaceRoute::Correct { id } => correct_route(api, call, id).await,
        SpaceRoute::Forget { id } => forget_route(api, &call.parts, id).await,
        SpaceRoute::Project(route) => projects::serve(api, call, route).await,
    }
}

pub(super) async fn accounts_possible<S: Services>(api: &Arc<Api<S>>) -> bool {
    if let Some(market) = api.plugin_market().await {
        return super::marketplace::connected_programs::<S>(&market).is_none_or(|programs| !programs.is_empty());
    }
    if api.config.intelligence.ai_providers {
        return true;
    }
    let setting = api
        .db(|store| store.read(|db| S::AccountsHousehold::setting(db, "ai.reader_opencode")))
        .await;
    match setting {
        Ok(value) => value.as_deref() == Some("true"),
        Err(error) => {
            tracing::warn!(%error, "readers' OpenCode setting couldn't be read");
            true
        }
    }
}

pub(super) fn ndjson_only(parts: &Parts) -> bool {
    let Some(accept) = parts.headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let types: Vec<&str> = accept
        .split(',')
        .map(|t| t.split(';').next().unwrap_or_default().trim())
        .filter(|t| !t.is_empty())
        .collect();
    !types.is_empty()
        && types.iter().all(|t| {
            !t.eq_ignore_ascii_case("application/json") && !t.eq_ignore_ascii_case("application/*") && *t != "*/*"
        })
}

pub(super) fn refused_json(reply: Response) -> Response {
    let json = reply
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|t| t.as_bytes().starts_with(b"application/json"));
    if !json {
        return reply;
    }
    let (mut parts, _) = reply.into_parts();
    parts.status = StatusCode::NOT_ACCEPTABLE;
    parts.headers.remove(header::CONTENT_TYPE);
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::empty())
}

pub(super) fn again(stop: Stop) -> Stop {
    match stop {
        Stop::Reply(mut reply) => {
            private(reply.headers_mut());
            Stop::Reply(reply)
        }
        stop @ (Stop::Fail(_) | Stop::Library(_)) => stop,
    }
}

pub(super) fn trust<S: Services>(api: &Api<S>, parts: &Parts) -> Result<(), Stop> {
    if trusted(api, parts) {
        Ok(())
    } else {
        Err(again(untrusted()))
    }
}

async fn reader_id<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<(String, Option<Token>), Stop> {
    let token = token(api, parts, display).await?;
    let id = act(api, token.clone(), display, false, |_, grant, _| Ok(grant.id.clone())).await?;
    Ok((id, token))
}

async fn early_reader<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<(String, Option<Token>), Stop> {
    early(reader_id(api, parts, display).await)
}

async fn on_threads<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&Arc<Threads<S>>) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let threads = api.threads()?;
    Ok(
        tokio::task::spawn_blocking(wordperch_signals::trace::database(move || work(&threads)))
            .await
            .unwrap_or_else(|_| Err(Error::Internal("the request's database work failed")))?,
    )
}

pub(super) fn accounts<S: Services>(
    reader: String,
    ids: Vec<String>,
) -> impl Fn(&rusqlite::Connection) -> wordperch_store::Result<ReaderAccounts<S>> {
    move |db| ReaderAccounts::<S>::read(db, &reader, ids.clone())
}

pub(super) async fn account_ids<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<String>, Stop> {
    let routes = super::running::routes_for(api, reader).await?;
    Ok(routes.iter().map(|r| r.choice_id()).collect())
}

pub(super) fn reply(value: &impl Wire) -> Response {
    let mut response = (StatusCode::OK, Body::from(wire::text(value, Mode::Full))).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    private(response.headers_mut());
    response
}

async fn tasks_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let list = on_threads(api, move |t| t.tasks().list(&reader)).await?;
    Ok(reply(&list))
}

async fn task_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    early(id_in(&id, 1..=64, "ai_task_not_found"))?;
    let task = on_threads(api, move |t| t.tasks().get(&reader, &id)).await?;
    Ok(reply(&task.ok_or(Error::Failure("ai_task_not_found"))?))
}

async fn cancel_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_task_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let task = on_threads(api, move |t| {
        t.stop_task(&reader, &id, &accounts::<S>(reader.clone(), ids.clone()))?;
        t.tasks().cancel(&reader, &id)
    })
    .await?;
    Ok(reply(&task))
}

async fn retry_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_task_not_found")?;
    Ok(reply(&super::tidying::again(api, &reader, id).await?))
}

struct Watching<S: Services> {
    api: Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    reader: String,
    seen: tokio::time::Instant,
}

impl<S: Services> Watching<S> {
    async fn signed_in(&mut self) -> bool {
        if self.seen.elapsed() < GLANCE {
            return true;
        }
        self.seen = tokio::time::Instant::now();
        let who = act(&self.api, self.token.clone(), self.display, false, |_, grant, _| {
            Ok(grant.id.clone())
        });
        who.await.is_ok_and(|id| id == self.reader)
    }
}

async fn events_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, token) = early_reader(api, parts, display).await?;
    let (server, line) = (Arc::clone(api), api.live.reader(&reader));
    let mut watching = Watching {
        api: Arc::clone(api),
        token,
        display,
        reader: reader.clone(),
        seen: tokio::time::Instant::now(),
    };
    let mut feed = on_threads(api, move |t| t.tasks().subscribe(&reader)).await?;
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    let closing = api.config.upkeep.closing.clone();
    tokio::spawn(async move {
        let mut mark = server.live.mark(&line);
        let mut lines = std::collections::VecDeque::from([feed.snapshot().clone(), Event::Marked(mark.clone())]);
        loop {
            if !written(&mut writer, &mut lines).await {
                return;
            }
            let news = tokio::select! {
                news = tokio::time::timeout(PING, feed.next()) => news,
                now = server.live.marked_other_than(&line, &mark) => {
                    mark = now;
                    Ok(Some(Event::Marked(mark.clone())))
                }
                () = closing.begun() => return,
            };
            if !watching.signed_in().await {
                return;
            }
            match news {
                Ok(Some(event)) => lines.push_back(event),
                Ok(None) => return,
                Err(_) => lines.push_back(Event::Ping),
            }
            if lines.len() > BEHIND {
                lines.pop_front();
            }
        }
    });
    let mut response = (
        StatusCode::OK,
        Body::from_stream(tokio_util::io::ReaderStream::new(out)),
    )
        .into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-ndjson"));
    response.extensions_mut().insert(super::activity::OnlyNews);
    private(response.headers_mut());
    Ok(response)
}

async fn written(writer: &mut tokio::io::DuplexStream, lines: &mut std::collections::VecDeque<Event>) -> bool {
    while let Some(event) = lines.pop_front() {
        if writer.write_all(wire::line(&event).as_bytes()).await.is_err() || writer.flush().await.is_err() {
            return false;
        }
    }
    true
}

async fn models_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, token) = early_reader(api, parts, display).await?;
    let routes = super::running::routes_for(api, &reader).await?;
    let states = futures_util::future::join_all(routes.iter().map(|route| {
        let reader = reader.as_str();
        async move {
            match route.connections().status(reader).await {
                Ok(AccountStatus::Connected) => "connected",
                Ok(_) => "needs_sign_in",
                Err(_) => "offline",
            }
        }
    }))
    .await;
    let options: Vec<_> = routes.iter().zip(states).map(|(r, state)| r.option(state)).collect();
    let choosing: Vec<_> = routes.iter().filter(|r| r.chooses_model()).collect();
    futures_util::future::join_all(choosing.iter().map(|r| r.learn_models(&reader))).await;
    let choosers: Vec<String> = choosing
        .iter()
        .filter(|r| r.id() == "openrouter")
        .map(|r| r.choice_id())
        .collect();
    let listed: HashMap<String, Vec<catalog::Model>> = choosing
        .iter()
        .filter(|r| !choosers.contains(&r.choice_id()))
        .map(|r| (r.choice_id(), r.models(&reader)))
        .collect();
    let open_router = if choosers.is_empty() {
        Vec::new()
    } else {
        api.open_router.list().all().await.unwrap_or_default()
    };
    let language = super::support::language(parts);
    let models = act(api, token, display, false, move |db, grant, _| {
        let settings = S::AiPreferences::read(db, &grant.id)?.settings;
        let chosen = S::AiThreads::chosen(db, &grant.id)?;
        let recent = S::AiThreads::recent(db, &grant.id)?;
        Ok(catalog::of(&catalog::Inputs {
            options: &options,
            settings: Some(&settings),
            chosen: &chosen,
            recent: &recent,
            choosers: &choosers,
            listed: Some(&listed),
            open_router: &open_router,
            language,
            ..catalog::Inputs::default()
        }))
    })
    .await?;
    Ok(reply(&models))
}

pub(super) struct OpenRouterModels<S: Services>(std::sync::OnceLock<crate::hosts::OpenRouterList<S>>);

impl<S: Services> Default for OpenRouterModels<S> {
    fn default() -> Self {
        Self(std::sync::OnceLock::new())
    }
}

impl<S: Services> std::fmt::Debug for OpenRouterModels<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenRouterModels")
    }
}

impl<S: Services> OpenRouterModels<S> {
    fn list(&self) -> &crate::hosts::OpenRouterList<S> {
        self.0.get_or_init(S::openrouter_models)
    }
}

async fn favorites_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, display).await?;
    let input: Favorites = call.json(16_384, "invalid_preferences").await.map_err(again)?;
    let favorites = input.favorites.clone();
    on_threads(api, move |t| t.favor(&reader, &favorites)).await?;
    Ok(reply(&input))
}

async fn ready_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, false).await?;
    let opened: ModelChoice = call.json(1024, "invalid_preferences").await.map_err(again)?;
    for route in super::running::routes_for(api, &reader).await? {
        if route.choice_id() == opened.account {
            route.connections().stand_by(&reader);
        }
    }
    Ok(no_content())
}

async fn admin_route<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    let tasks = on_threads(api, |t| t.tasks().admin()).await?;
    Ok(reply(&tasks))
}

async fn admin_cancel_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    id_in(&id, 1..=64, "ai_task_not_found")?;
    let task = on_threads(api, move |t| t.tasks().cancel_background(&id)).await?;
    Ok(reply(&task))
}

pub(super) fn sweep_before_start<S: Services>(state: &std::path::Path) -> bool {
    let file = state.join(wordperch_store::DATABASE_FILE);
    if !file.exists() {
        return true;
    }
    if wordperch_store::upgrade_interrupted(state) {
        tracing::warn!("the AI task sweep waits until the database is upgraded");
        return false;
    }
    match wordperch_store::Store::open(&file) {
        Ok(store) => sweep_late::<S>(&store),
        Err(error) => {
            tracing::warn!(%error, "the AI task sweep could not open the database");
            false
        }
    }
}

pub(super) fn sweep_late<S: Services>(store: &wordperch_store::Store) -> bool {
    let swept = store.write(|tx| S::AiTaskStore::sweep(tx, wordperch_intelligence_api::tasks::store::now_ms()));
    match swept {
        Ok(count) => {
            tracing::info!(count, "AI tasks left running by the last start were marked failed");
            true
        }
        Err(error) => {
            tracing::warn!(%error, "the AI task sweep failed");
            false
        }
    }
}

#[cfg(test)]
mod tests;
