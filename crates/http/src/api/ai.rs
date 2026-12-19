#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]
use crate::hosts::{Answerer, ReaderAccounts, SharedAccounts, Threads};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use wordperch_intelligence_api::catalog::{Favorites, OpenRouterList as _};
use wordperch_intelligence_api::preferences::PreferencesCalls as _;
use wordperch_intelligence_api::providers::readers::ReaderProviders as _;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::tasks::store::{StoreCalls as _, Subscription as _, Tasks as _};
use wordperch_intelligence_api::threads::{
    Filter, NewThread, Outgoing, Question, ReaderAccounts as _, ThreadChange, Threads as _, ThreadsCalls as _,
};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, id_in, token, trusted, untrusted};
use super::reading::param;
use super::support::private;
use crate::Services;
use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::OptionalExtension as _;
use tokio::io::AsyncWriteExt as _;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::answers;
use wordperch_intelligence_api::catalog;
use wordperch_intelligence_api::providers::AccountStatus;
use wordperch_intelligence_api::tasks::model::{Event, Message, Part, Role};
use wordperch_intelligence_api::tasks::wire::{self, Mode, Wire};
use wordperch_store::Error;

const PING: Duration = Duration::from_secs(25);
const BEHIND: usize = 256;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Tasks { display: bool },
    Events { display: bool },
    Task { id: String, display: bool },
    Cancel { id: String, display: bool },
    Threads { display: bool },
    Create { display: bool },
    Models { display: bool },
    Favorites { display: bool },
    Thread { id: String, display: bool },
    Change { id: String, display: bool },
    Delete { id: String, display: bool },
    Stop { id: String, display: bool },
    Send { id: String, display: bool },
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
        (&Method::PUT, "models/favorites") => Route::Favorites { display },
        (method, rest) if rest.starts_with("tasks/") => {
            let path = rest.strip_prefix("tasks/")?;
            match (method, path.split_once('/')) {
                (&Method::GET, None) => Route::Task { id: id(path)?, display },
                (&Method::POST, Some((task, "cancel"))) => Route::Cancel { id: id(task)?, display },
                _ => return None,
            }
        }
        (method, rest) if rest.starts_with("threads/") => {
            let path = rest.strip_prefix("threads/")?;
            match (method, path.split_once('/')) {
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
            }
        }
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
        Route::Threads { display } => threads_route(api, &call.parts, display).await,
        Route::Create { display } => create_route(api, &mut call, display).await,
        Route::Models { display } => models_route(api, &call.parts, display).await,
        Route::Favorites { display } => favorites_route(api, &mut call, display).await,
        Route::Thread { id, display } => thread_route(api, &call.parts, id, display).await,
        Route::Change { id, display } => change_route(api, &mut call, id, display).await,
        Route::Delete { id, display } => delete_route(api, &call.parts, id, display).await,
        Route::Stop { id, display } => stop_route(api, &call.parts, id, display).await,
        Route::Send { id, display } => send_route(api, &mut call, id, display).await,
        Route::Admin => {
            let listed = admin_route(api, &call.parts).await;
            return Ok(finish(Private::After, listed));
        }
        Route::AdminCancel { id } => admin_cancel_route(api, &call.parts, id).await,
    };
    let reply = finish(Private::Before, result);
    Ok(if ndjson_only { refused_json(reply) } else { reply })
}

pub(super) async fn accounts_possible<S: Services>(api: &Arc<Api<S>>) -> bool {
    if api.config.intelligence.ai_providers {
        return true;
    }
    let setting = api
        .db(|store| {
            store.read(|db| {
                Ok(db
                    .query_row(
                        "SELECT value FROM server_setting WHERE name='ai.reader_opencode'",
                        [],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()?)
            })
        })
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
        stop => stop,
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
) -> Result<(String, Option<String>), Stop> {
    let token = token(api, parts, display).await?;
    let id = act(api, token.clone(), display, false, |_, grant, _| Ok(grant.id.clone())).await?;
    Ok((id, token))
}

async fn early_reader<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<(String, Option<String>), Stop> {
    early(reader_id(api, parts, display).await)
}

async fn on_threads<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&Arc<Threads<S>>) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let threads = api.threads()?;
    Ok(tokio::task::spawn_blocking(move || work(&threads))
        .await
        .unwrap_or_else(|_| Err(Error::Internal("the request's database work failed")))?)
}

fn accounts<S: Services>(
    reader: String,
    ids: Vec<String>,
) -> impl Fn(&rusqlite::Connection) -> wordperch_store::Result<ReaderAccounts<S>> {
    move |db| ReaderAccounts::<S>::read(db, &reader, ids.clone())
}

async fn account_ids<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<String>, Stop> {
    let routes = super::running::routes_for(api, reader).await?;
    Ok(routes.iter().map(|r| r.choice_id()).collect())
}

fn reply(value: &impl Wire) -> Response {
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

async fn events_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let mut feed = on_threads(api, move |t| t.tasks().subscribe(&reader)).await?;
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        let mut lines = std::collections::VecDeque::from([feed.snapshot().clone()]);
        loop {
            while let Some(event) = lines.pop_front() {
                if writer.write_all(wire::line(&event).as_bytes()).await.is_err() || writer.flush().await.is_err() {
                    return;
                }
            }
            match tokio::time::timeout(PING, feed.next()).await {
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
    private(response.headers_mut());
    Ok(response)
}

async fn threads_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let filter = Filter {
        book: param(parts, "book"),
        mode: param(parts, "mode"),
        q: param(parts, "q"),
        archived: param(parts, "archived").as_deref() == Some("true"),
    };
    let ids = account_ids(api, &reader).await?;
    let list = on_threads(api, move |t| {
        t.tasks()
            .store()
            .read(|db| t.list(db, &reader, &filter, &accounts::<S>(reader.clone(), ids.clone())))
    })
    .await?;
    Ok(reply(&list))
}

async fn create_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: NewThread = call.json(4096, "invalid_ai_thread").await.map_err(again)?;
    let title = match &input.book {
        Some(book) => {
            let opened = super::catalog::reader(api, token, display).await?;
            Some(super::book::series_name(api, &opened, book).await?)
        }
        None => None,
    };
    let id = wordperch_store::uuid()?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.create(
            &reader,
            &input,
            title.as_deref(),
            &id,
            &accounts::<S>(reader.clone(), ids.clone()),
        )
    })
    .await?;
    Ok(reply(&thread))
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

async fn thread_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let page = on_threads(api, move |t| {
        t.tasks()
            .store()
            .read(|db| t.page(db, &reader, &id, &accounts::<S>(reader.clone(), ids.clone())))
    })
    .await?;
    Ok(reply(&page))
}

async fn change_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, display).await?;
    let input: ThreadChange = call.json(4096, "invalid_ai_thread").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.change(&reader, &id, &input, &accounts::<S>(reader.clone(), ids.clone()))
    })
    .await?;
    Ok(reply(&thread))
}

async fn delete_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    on_threads(api, move |t| {
        t.delete(&reader, &id, &accounts::<S>(reader.clone(), ids.clone()))
    })
    .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    private(response.headers_mut());
    Ok(response)
}

async fn stop_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.stop(&reader, &id, &accounts::<S>(reader.clone(), ids.clone()))
    })
    .await?;
    Ok(reply(&thread))
}

async fn send_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: Outgoing = call.json(16_384, "invalid_question").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let answerer = answers(api.clone(), token, display);
    let ids = account_ids(api, &reader).await?;
    let shared: SharedAccounts<S> = Arc::new(accounts::<S>(reader.clone(), ids));
    let sent = on_threads(api, move |t| t.send(&reader, &id, &input, &shared, answerer)).await?;
    Ok(reply(&sent))
}

fn answers<S: Services>(api: Arc<Api<S>>, token: Option<String>, display: bool) -> Answerer {
    Arc::new(move |question: Question| {
        let (api, token) = (api.clone(), token.clone());
        Box::pin(async move { thread_answer(&api, token, display, question).await.map_err(failed) })
    })
}

fn failed(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        Stop::Reply(_) => Error::Failure("server_error"),
    }
}

async fn thread_answer<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<String>,
    display: bool,
    question: Question,
) -> Result<wordperch_intelligence_api::threads::Answer, Stop> {
    let book = question.thread.book.clone().ok_or(Error::Failure("book_not_found"))?;
    let text_of = |m: &Message| {
        m.parts
            .iter()
            .find_map(|p| match p {
                Part::Text { text } => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_default()
    };
    let text = text_of(&question.message);
    let choice = Some(question.choice.account.clone());
    match question.thread.mode.as_str() {
        "ask" | "explain" => {
            let previous = question
                .earlier
                .iter()
                .rev()
                .find(|m| m.role == Role::Reader)
                .map(text_of);
            let quote = question
                .message
                .context
                .iter()
                .find_map(|c| c.quote.as_deref().filter(|q| !utf16::is_blank(q)));
            let input = super::ask::AskInput {
                question: answers::explained(&text, quote),
                previous: previous.map(|p| utf16::take(&p, 300).into_owned()),
                note_id: None,
                choice,
                operation_id: Some(question.operation.clone()),
                model: question.choice.model.clone(),
            };
            let reader = super::catalog::reader(api, token, display).await?;
            let link = Some(&question.link);
            let answer = Box::pin(super::ask::ask(api, &reader, &book, input, link)).await?;
            Ok(answers::ask_parts(&answer))
        }
        "words" if !display => {
            let input = super::ask::WordRequest {
                word: text,
                sentence: None,
                translate_to: None,
                define: true,
                choice,
                location: None,
                operation_id: Some(question.operation.clone()),
                model: question.choice.model.clone(),
            };
            let dictionary = super::ask::dictionary()?;
            let reader = super::catalog::reader(api, token, display).await?;
            let link = Some(&question.link);
            let word = Box::pin(super::ask::word(api, &reader, &book, input, dictionary, link)).await?;
            Ok(answers::word_parts(&word))
        }
        _ => Err(Stop::Fail(Error::Failure("ai_thread_mode_unsupported"))),
    }
}

async fn admin_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    super::account::owner(api, parts).await?;
    let tasks = on_threads(api, |t| t.tasks().admin()).await?;
    Ok(reply(&tasks))
}

async fn admin_cancel_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    super::account::owner(api, parts).await.map_err(again)?;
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
