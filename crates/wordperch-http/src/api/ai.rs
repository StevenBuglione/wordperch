//! The reader's AI tasks and saved conversations (M8 slices 7a and 7b, Kotlin `intelligence/AiTaskRoutes.kt`): the
//! task list, one task, its NDJSON stream and Stop; conversations listed, made, read, changed, deleted, stopped and
//! sent a message; the chat's model menu and its favourites; the owner's background tasks. A paired TV has the
//! reader's routes under `/api/v2/display`.
//!
//! Rust takes these while it runs Intelligence (`WORDPERCH_RUST_INTELLIGENCE`, on by default since S9; see
//! [`super::Intelligence`]), and never while a local model is configured. The menu lists the reader's own AI accounts (slice 6's
//! [`super::ai_accounts`]) with OpenRouter's public list, and a message is answered with the account it names, each
//! model call one task through the gate ([`super::ask`], [`super::running`]).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::OptionalExtension as _;
use tokio::io::AsyncWriteExt as _;
use wordperch_accounts::Error;
use wordperch_domain::kotlin;
use wordperch_intelligence::assistant::KOTLIN_ANSWERS;
use wordperch_intelligence::assistant::answers;
use wordperch_intelligence::catalog::{self, Favorites};
use wordperch_intelligence::openrouter;
use wordperch_intelligence::preferences;
use wordperch_intelligence::providers::AccountStatus;
use wordperch_intelligence::providers::router;
use wordperch_intelligence::tasks::model::Event;
use wordperch_intelligence::tasks::model::{Message, Part, Role};
use wordperch_intelligence::tasks::wire::{self, Mode, Wire};
use wordperch_intelligence::threads::{
    self, Answerer, Filter, NewThread, Outgoing, Question, ReaderAccounts, SharedAccounts, ThreadChange, Threads,
};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, id_in, token, trusted, untrusted};
use super::reading::param;
use super::support::private;

/// How often the stream says it is still there (`AI_TASK_PING_MS`).
const PING: Duration = Duration::from_secs(25);
/// The lines a slow reader may fall behind by before the oldest go (the stream's `Channel(256, DROP_OLDEST)`).
const BEHIND: usize = 256;

/// One route; `display` for a paired TV's twin.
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

/// `local` is the path after `/api/v2/`.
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

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    if api.config.local_model {
        return Err(call.back());
    }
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
            return finish(call, Private::After, listed);
        }
        Route::AdminCancel { id } => admin_cancel_route(api, &call.parts, id).await,
    };
    let result = result.map_err(|stop| match stop {
        Stop::Fail(Error::Failure(KOTLIN_ANSWERS)) => Stop::Forward,
        stop => stop,
    });
    finish(call, Private::Before, result).map(|reply| if ndjson_only { refused_json(reply) } else { reply })
}

/// Whether a reader may have AI accounts of their own: the operator lists a provider, or the owner turned on readers'
/// OpenCode (`ServerSettings.readerOpenCode`, a strict `true`). Kotlin's `AccountRoutes.routesFor` is empty otherwise.
pub(super) async fn accounts_possible(api: &Arc<Api>) -> bool {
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
            // A setting that can't be read is Kotlin's to judge.
            tracing::warn!(%error, "readers' OpenCode setting couldn't be read; Kotlin answers");
            true
        }
    }
}

/// Whether the request accepts only NDJSON: Ktor's content negotiation then has no converter for a JSON reply.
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

/// A JSON reply Ktor could not send to a request that accepts no JSON: `406 Not Acceptable`, empty, with the
/// headers the route set first. Streams and empty replies are unaffected.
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

/// A reply the route made after `privateResponse()` gets those headers again, as Kotlin's `call.error` adds its own.
pub(super) fn again(stop: Stop) -> Stop {
    match stop {
        Stop::Reply(mut reply) => {
            private(reply.headers_mut());
            Stop::Reply(reply)
        }
        stop => stop,
    }
}

/// `trustedMutation`, after `privateResponse()`.
pub(super) fn trust(api: &Api, parts: &Parts) -> Result<(), Stop> {
    if trusted(api, parts) {
        Ok(())
    } else {
        Err(again(untrusted()))
    }
}

/// `library.aiTaskReader(cookie, display)`: the reader, still signed in the same way.
async fn reader_id(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<(String, Option<String>), Stop> {
    let token = token(api, parts, display).await?;
    let id = act(api, token.clone(), display, false, |_, grant, _| Ok(grant.id.clone())).await?;
    Ok((id, token))
}

/// `reader()` before the reply is private: its refusal carries the private headers once.
async fn early_reader(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<(String, Option<String>), Stop> {
    early(reader_id(api, parts, display).await)
}

/// The conversations, built on the shared store the first time they're needed.
async fn on_threads<T: Send + 'static>(
    api: &Arc<Api>,
    work: impl FnOnce(&Arc<Threads>) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let threads = api.threads()?;
    Ok(tokio::task::spawn_blocking(move || work(&threads))
        .await
        .unwrap_or_else(|_| Err(Error::Internal("the request's database work failed")))?)
}

/// `aiAccounts(reader)`: the choice ids of the accounts `reader` may pick, and their default model (read as Kotlin
/// reads it).
fn accounts(
    reader: String,
    ids: Vec<String>,
) -> impl Fn(&rusqlite::Connection) -> wordperch_accounts::Result<ReaderAccounts> {
    move |db| ReaderAccounts::read(db, &reader, ids.clone())
}

/// The choice ids of the account routes `reader` may pick (`routesFor`).
async fn account_ids(api: &Arc<Api>, reader: &str) -> Result<Vec<String>, Stop> {
    let routes = super::running::routes_for(api, reader).await?;
    Ok(routes.iter().map(|r| r.choice_id()).collect())
}

/// A JSON reply in the routes' encoding, private.
fn reply(value: &impl Wire) -> Response {
    let mut response = (StatusCode::OK, Body::from(wire::text(value, Mode::Full))).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    private(response.headers_mut());
    response
}

/// `GET …/ai/tasks`: what is running and what ran this week.
async fn tasks_route(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let list = on_threads(api, move |t| t.tasks().list(&reader)).await?;
    Ok(reply(&list))
}

/// `GET …/ai/tasks/{id}`.
async fn task_route(api: &Arc<Api>, parts: &Parts, id: String, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    early(id_in(&id, 1..=64, "ai_task_not_found"))?;
    let task = on_threads(api, move |t| t.tasks().get(&reader, &id)).await?;
    Ok(reply(&task.ok_or(Error::Failure("ai_task_not_found"))?))
}

/// `POST …/ai/tasks/{id}/cancel`: Stop. A conversation's answer stops too.
async fn cancel_route(api: &Arc<Api>, parts: &Parts, id: String, display: bool) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_task_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let task = on_threads(api, move |t| {
        t.stop_task(&reader, &id, &accounts(reader.clone(), ids.clone()))?;
        t.tasks().cancel(&reader, &id)
    })
    .await?;
    Ok(reply(&task))
}

/// `GET …/ai/tasks/events`: one NDJSON stream of the reader's tasks, the snapshot first, a ping after 25 quiet seconds.
async fn events_route(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let mut feed = on_threads(api, move |t| t.tasks().subscribe(&reader)).await?;
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        let mut lines = std::collections::VecDeque::from([feed.snapshot.clone()]);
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

/// `GET …/ai/threads?book=&mode=&q=&archived=`.
async fn threads_route(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let filter = early((|| {
        Ok(Filter {
            book: param(parts, "book")?,
            mode: param(parts, "mode")?,
            q: param(parts, "q")?,
            archived: param(parts, "archived")?.as_deref() == Some("true"),
        })
    })())?;
    let ids = account_ids(api, &reader).await?;
    let list = on_threads(api, move |t| {
        t.tasks()
            .store()
            .read(|db| t.list(db, &reader, &filter, &accounts(reader.clone(), ids.clone())))
    })
    .await?;
    Ok(reply(&list))
}

/// `POST …/ai/threads`: a new conversation, about a book the reader may open when it names one.
async fn create_route(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: NewThread = call.json(4096).await.map_err(again)?;
    let title = match &input.book {
        Some(book) => {
            let opened = super::catalog::reader(api, token, display).await?;
            Some(super::book::series_name(api, &opened, book).await?)
        }
        None => None,
    };
    let id = wordperch_accounts::uuid()?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.create(
            &reader,
            &input,
            title.as_deref(),
            &id,
            &accounts(reader.clone(), ids.clone()),
        )
    })
    .await?;
    Ok(reply(&thread))
}

/// `GET …/ai/models`: the chat's model menu: the reader's accounts, each as connected as its provider says (asking
/// never sends book text), with the models it lets them pick (OpenRouter's from its public list), and their
/// settings, choices and recent models.
async fn models_route(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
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
    let choosing: Vec<_> = routes.iter().filter(|r| r.chooses_model).collect();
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
        let settings = preferences::read(db, &grant.id)?.settings;
        let chosen = threads::chosen(db, &grant.id)?;
        let recent = threads::recent(db, &grant.id)?;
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

/// OpenRouter's public model list for the menu (`AiModelCatalog.openRouter`), made the first time a menu needs it
/// from `WORDPERCH_OPENROUTER_MODELS` (`router::catalogue`); an address Kotlin would refuse lists none.
#[derive(Default)]
pub(super) struct OpenRouterModels(std::sync::OnceLock<catalog::OpenRouterList>);

impl std::fmt::Debug for OpenRouterModels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenRouterModels")
    }
}

impl OpenRouterModels {
    fn list(&self) -> &catalog::OpenRouterList {
        self.0.get_or_init(|| {
            let var = |name: &str| std::env::var(name).ok();
            let fetch: catalog::Fetch = match openrouter::Addresses::read(&var) {
                Ok(addresses) => router::catalogue(addresses.models),
                Err(_) => Box::new(|| Box::pin(async { None })),
            };
            catalog::OpenRouterList::new(fetch)
        })
    }
}

/// `PUT …/ai/models/favorites`: the models the reader starred, echoed back.
async fn favorites_route(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, display).await?;
    let input: Favorites = call.json(16_384).await.map_err(again)?;
    let favorites = input.favorites.clone();
    on_threads(api, move |t| t.favor(&reader, &favorites)).await?;
    Ok(reply(&input))
}

/// `GET …/ai/threads/{id}`: the conversation and its messages.
async fn thread_route(api: &Arc<Api>, parts: &Parts, id: String, display: bool) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let page = on_threads(api, move |t| {
        t.tasks()
            .store()
            .read(|db| t.page(db, &reader, &id, &accounts(reader.clone(), ids.clone())))
    })
    .await?;
    Ok(reply(&page))
}

/// `PATCH …/ai/threads/{id}`: its title, pin, archive or model.
async fn change_route(api: &Arc<Api>, call: &mut Call, id: String, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, display).await?;
    let input: ThreadChange = call.json(4096).await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.change(&reader, &id, &input, &accounts(reader.clone(), ids.clone()))
    })
    .await?;
    Ok(reply(&thread))
}

/// `DELETE …/ai/threads/{id}`: 204, private.
async fn delete_route(api: &Arc<Api>, parts: &Parts, id: String, display: bool) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    on_threads(api, move |t| {
        t.delete(&reader, &id, &accounts(reader.clone(), ids.clone()))
    })
    .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    private(response.headers_mut());
    Ok(response)
}

/// `POST …/ai/threads/{id}/stop`: the answer being written stops.
async fn stop_route(api: &Arc<Api>, parts: &Parts, id: String, display: bool) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.stop(&reader, &id, &accounts(reader.clone(), ids.clone()))
    })
    .await?;
    Ok(reply(&thread))
}

/// `POST …/ai/threads/{id}/messages`: the reader's message saved, and its answer started in the background. Ask,
/// Explain and Words answer as their own screens do ([`super::ask`]); a TV has no Words.
async fn send_route(api: &Arc<Api>, call: &mut Call, id: String, display: bool) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: Outgoing = call.json(16_384).await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let answerer = answers(api.clone(), token, display);
    let ids = account_ids(api, &reader).await?;
    let shared: SharedAccounts = Arc::new(accounts(reader.clone(), ids));
    let sent = on_threads(api, move |t| t.send(&reader, &id, &input, &shared, answerer)).await?;
    Ok(reply(&sent))
}

/// `threadAnswers`: how a conversation's message is answered, for the reader the cookie belongs to.
fn answers(api: Arc<Api>, token: Option<String>, display: bool) -> Answerer {
    Arc::new(move |question: Question| {
        let (api, token) = (api.clone(), token.clone());
        Box::pin(async move { thread_answer(&api, token, display, question).await.map_err(failed) })
    })
}

/// A route's stop, as a conversation's answer shows it: a failure's own code, and anything Kotlin would have
/// answered as the server's error.
fn failed(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) if !matches!(error, Error::Failure(KOTLIN_ANSWERS)) => error,
        Stop::Library(code) => Error::Failure(code),
        _ => Error::Failure("server_error"),
    }
}

/// The answer to one message: Ask and Explain ask about the book with the previous question and the passage the
/// reader attached; Words looks the message up as a word.
async fn thread_answer(
    api: &Arc<Api>,
    token: Option<String>,
    display: bool,
    question: Question,
) -> Result<threads::Answer, Stop> {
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
                .find_map(|c| c.quote.as_deref().filter(|q| !kotlin::is_blank(q)));
            let input = super::ask::AskInput {
                question: answers::explained(&text, quote),
                previous: previous.map(|p| kotlin::take(&p, 300).into_owned()),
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

/// `GET /admin/ai/tasks`: the owner's view of background tasks, and how many readers' tasks are running.
async fn admin_route(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    super::account::owner(api, parts).await?;
    let tasks = on_threads(api, |t| t.tasks().admin()).await?;
    Ok(reply(&tasks))
}

/// `POST /admin/ai/tasks/{id}/cancel`: the owner stops a background task.
async fn admin_cancel_route(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    super::account::owner(api, parts).await.map_err(again)?;
    id_in(&id, 1..=64, "ai_task_not_found")?;
    let task = on_threads(api, move |t| t.tasks().cancel_background(&id)).await?;
    Ok(reply(&task))
}

/// The task sweep's place (S9): before the Kotlin child starts, so no task either process runs is swept. `true` when
/// it ran, or there was nothing to sweep. Kotlin never sweeps under `intelligence-runs`; when this can't run (an
/// interrupted upgrade Kotlin must finish first, a failure), [`sweep_late`] runs when the task store is first made.
pub(super) fn sweep_before_start(state: &std::path::Path) -> bool {
    let file = state.join(wordperch_store::DATABASE_FILE);
    if !file.exists() {
        return true;
    }
    if wordperch_store::upgrade_interrupted(state) {
        tracing::warn!("the AI task sweep waits until the database is upgraded");
        return false;
    }
    match wordperch_store::Store::open(&file) {
        Ok(store) => sweep_late(&store),
        Err(error) => {
            tracing::warn!(%error, "the AI task sweep could not open the database");
            false
        }
    }
}

/// Marks every task left queued or running failed (`server_restarted`); `false` if it failed.
pub(super) fn sweep_late(store: &wordperch_store::Store) -> bool {
    let swept = store
        .write(|tx| wordperch_intelligence::tasks::store::sweep(tx, wordperch_intelligence::tasks::store::now_ms()));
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
mod tests {
    use super::*;

    fn accept(value: &str) -> Parts {
        let request = axum::http::Request::builder()
            .header(header::ACCEPT, value)
            .body(())
            .unwrap();
        request.into_parts().0
    }

    #[test]
    fn only_a_request_that_takes_no_json_is_refused_json() {
        for value in [
            "application/x-ndjson",
            "text/plain",
            "text/*",
            "application/x-ndjson, text/plain;q=0.5",
        ] {
            assert!(ndjson_only(&accept(value)), "{value}");
        }
        for value in [
            "application/json",
            "APPLICATION/JSON",
            "application/*",
            "*/*",
            "application/x-ndjson, */*;q=0.1",
        ] {
            assert!(!ndjson_only(&accept(value)), "{value}");
        }
        let none = axum::http::Request::builder().body(()).unwrap().into_parts().0;
        assert!(!ndjson_only(&none));
    }

    #[test]
    fn routes_are_matched_as_ktor_matches_them() {
        let get = &Method::GET;
        assert!(matches!(
            route(get, "me/ai/tasks/events"),
            Some(Route::Events { display: false })
        ));
        assert!(matches!(
            route(get, "display/me/ai/tasks"),
            Some(Route::Tasks { display: true })
        ));
        assert!(matches!(route(get, "me/ai/tasks/a%20b"), Some(Route::Task { id, .. }) if id == "a b"));
        assert!(matches!(
            route(&Method::POST, "me/ai/threads/t/stop"),
            Some(Route::Stop { .. })
        ));
        assert!(matches!(
            route(&Method::POST, "display/me/ai/threads/t/messages"),
            Some(Route::Send { display: true, .. })
        ));
        assert!(matches!(route(get, "admin/ai/tasks"), Some(Route::Admin)));
        assert!(matches!(
            route(&Method::POST, "admin/ai/tasks/a%20b/cancel"),
            Some(Route::AdminCancel { id }) if id == "a b"
        ));
        for (method, path) in [
            (get, "me/ai/tasks/"),
            (get, "me/ai/openrouter"),
            (get, "me/ai/tasks/a/b"),
            (&Method::GET, "admin/ai/tasks/"),
            (&Method::POST, "admin/ai/tasks"),
            (&Method::POST, "admin/ai/tasks/a/b/cancel"),
            (&Method::GET, "display/admin/ai/tasks"),
        ] {
            assert!(route(method, path).is_none(), "{path}");
        }
    }
}
