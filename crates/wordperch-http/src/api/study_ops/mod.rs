//! Study, its prepared requests and the reader's model settings (M8 slice 7b, Kotlin `StudyOperationRoutes.kt`,
//! `POST /books/{id}/study` in `AssistantRoutes.kt` and `DisplayRoutes.kt`, `GET`/`PATCH /me/intelligence` and
//! `GET /display/intelligence`, with `Library.prepareStudy`, `studyOperation`, `saveParagraph`, `restoreStudy`,
//! `runStudy`, `study`, `planStudy` and `intelligence`).
//!
//! Built dark with the rest of Intelligence (see [`super::Intelligence`]): Rust answers these only while no model can
//! (no local model, and no reader can have an AI account). A recap, quiz or Explain is then built from the passages
//! alone, a comparison has nothing to compare, and Settings offers only the passages and the server's choice. The
//! prepared tickets and the study drafts live in this process, as Kotlin's do in its own: a ticket Kotlin made is
//! unknown here, and the other way round, which only matters while the switch changes.

mod plan;
mod settings;

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::io::AsyncWriteExt as _;
use wordperch_accounts::{Error, now};
use wordperch_domain::intelligence::study::{StudyPage, StudyRequest};
use wordperch_domain::reading::shared::is_uuid;
use wordperch_intelligence::assistant::KOTLIN_ANSWERS;
use wordperch_intelligence::study::cache::Cache;
use wordperch_intelligence::study::operations::{Operations, Run, STALE, Save, Ticket};
use wordperch_intelligence::study::store as kept;
use wordperch_intelligence::study::wire::line;
use wordperch_intelligence::tasks::wire::{Mode, Wire};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, token, trusted, untrusted};
use super::book::with_book;
use super::catalog::{Reader, reader};
use super::edition::permitted;
use super::support::{json, private};

/// The tickets and drafts of this process (`studyOperations`, `studyCache`).
#[derive(Debug, Default)]
pub(super) struct State {
    operations: Arc<Operations>,
    cache: Cache,
}

impl State {
    fn operations(&self) -> Arc<Operations> {
        Arc::clone(&self.operations)
    }

    /// `clearStudyMemory`: the reader's tickets (for `book`, or all) end and their drafts go; the operations ended.
    pub(super) fn forget(&self, reader: &str, book: Option<&str>) -> Vec<String> {
        self.cache.forget(reader, book);
        self.operations.invalidate(reader, book, None)
    }

    /// `forgetSessionStudy`: the work one reader session started ends with it, at sign-out.
    pub(super) fn forget_session(&self, reader: &str, token: &str) {
        let session = self
            .operations
            .session(reader, false, &wordperch_crypto::tokens::verifier(token));
        self.operations.invalidate(reader, None, Some(&session));
    }
}

/// One route; `display` for a paired TV's twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Prepare { book: String, display: bool },
    Save { book: String, display: bool },
    Restore { book: String, display: bool },
    Run { book: String, display: bool },
    Status { id: String, display: bool },
    Cancel { id: String, display: bool },
    Study { book: String, display: bool },
    Settings { display: bool },
    Change,
}

impl Route {
    /// Kotlin's `rateLimit(pairingLimit)` covers a ticket's state and its cancel: the `display-pairing` bucket.
    pub(super) const fn paired(&self) -> bool {
        matches!(self, Self::Status { .. } | Self::Cancel { .. })
    }
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/intelligence") => return Some(Route::Settings { display: false }),
        (&Method::PATCH, "me/intelligence") => return Some(Route::Change),
        (&Method::GET, "display/intelligence") => return Some(Route::Settings { display: true }),
        _ => {}
    }
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    if let Some(operation) = rest.strip_prefix("intelligence/operations/") {
        return match (method, operation.strip_suffix("/cancel")) {
            (&Method::POST, Some(id)) => Some(Route::Cancel {
                id: super::segment(id)?,
                display,
            }),
            (&Method::GET, None) => Some(Route::Status {
                id: super::segment(operation)?,
                display,
            }),
            _ => None,
        };
    }
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    if method != Method::POST {
        return None;
    }
    Some(match action {
        "intelligence/prepare" => Route::Prepare { book, display },
        "intelligence/save" => Route::Save { book, display },
        "intelligence/restore" => Route::Restore { book, display },
        "intelligence/run" => Route::Run { book, display },
        "study" => Route::Study { book, display },
        _ => return None,
    })
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    // A ticket's state and cancel come here with Intelligence Kotlin's too, to be counted (see `Route::paired`).
    // Comparisons between models stay Kotlin's, so an operator who allows them keeps all of Study there.
    if !api.config.intelligence.rust || api.config.local_model || api.config.intelligence.comparisons {
        return Err(call.back());
    }
    let json_refused = super::ai::ndjson_only(&call.parts);
    let (private, result) = match route {
        Route::Prepare { book, display } => (Private::Before, prepare(api, &mut call, book, display).await),
        Route::Save { book, display } => (Private::Before, save(api, &mut call, book, display).await),
        Route::Restore { book, display } => (Private::Before, restore(api, &mut call, book, display).await),
        Route::Run { book, display } => (Private::Before, run(api, &mut call, book, display).await),
        Route::Status { id, display } => (Private::Before, status(api, &call.parts, id, display, false).await),
        Route::Cancel { id, display } => (Private::Before, status(api, &call.parts, id, display, true).await),
        Route::Study { book, display } => (Private::After, study(api, &mut call, book, display).await),
        Route::Settings { display } => settings::show(api, &call.parts, display).await,
        Route::Change => settings::change(api, &mut call).await,
    };
    let result = result.map_err(|stop| match stop {
        Stop::Fail(Error::Failure(KOTLIN_ANSWERS)) => Stop::Forward,
        stop => stop,
    });
    finish(call, private, result).map(|reply| {
        if json_refused {
            super::ai::refused_json(reply)
        } else {
            reply
        }
    })
}

pub(super) fn stale() -> Stop {
    Stop::Fail(Error::Failure(STALE))
}

/// A private JSON reply of a type written with every field.
fn full(value: &impl Wire) -> Response {
    let mut reply = json(StatusCode::OK, &value.wire(Mode::Full));
    private(reply.headers_mut());
    reply
}

/// The ticket routes' start: `privateResponse()`, `trustedMutation`, then the body. The reader is found after.
async fn private_request<T: serde::de::DeserializeOwned>(
    api: &Arc<Api>,
    call: &mut Call,
    maximum: usize,
) -> Result<T, Stop> {
    super::ai::trust(api, &call.parts)?;
    call.json(maximum).await.map_err(super::ai::again)
}

/// `grant(token)` or `displayGrant(token)`: the library, the cookie and the reader signed in with it.
async fn signed_in(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await?;
    reader(api, token, display).await
}

/// `Grant.studySession()`.
fn session(operations: &Operations, reader: &Reader) -> String {
    operations.session(&reader.grant.id, reader.grant.display, &reader.grant.digest)
}

/// `POST …/books/{id}/intelligence/prepare`.
async fn prepare(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let input: StudyRequest = private_request(api, call, 4096).await?;
    let invalid = !input.operation_id.as_deref().is_some_and(is_uuid)
        || !["quiz", "explain", "recap"].contains(&input.mode.as_str())
        || input.session.is_some()
        || !input.picks.is_empty()
        || input.index != 0
        || input
            .choice
            .as_deref()
            .is_some_and(|c| wordperch_domain::kotlin::utf16_len(c) > 256);
    if invalid {
        return Err(Stop::Fail(Error::Failure("invalid_question")));
    }
    let reader = signed_in(api, &call.parts, display).await?;
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, &input, &operations).await?;
    let prepared = operations.prepare(
        &reader.grant.id,
        &session(&operations, &reader),
        &book,
        &input,
        &planned.ticket(),
        now(),
    )?;
    Ok(full(&prepared))
}

/// `GET …/intelligence/operations/{id}` and its `cancel`: a ticket of this session, or stale.
async fn status(api: &Arc<Api>, parts: &Parts, id: String, display: bool, cancel: bool) -> Result<Response, Stop> {
    if cancel && !trusted(api, parts) {
        return Err(super::ai::again(untrusted()));
    }
    let token = token(api, parts, display).await?;
    let reader = act(api, token, display, false, |_, g, _| Ok(g.clone())).await?;
    let operations = api.study.operations();
    let mine = operations.session(&reader.id, reader.display, &reader.digest);
    let ticket = operations.lookup(&reader.id, &mine, &id, None, None, now())?;
    Ok(full(&ticket.ok_or_else(stale)?.status(cancel)))
}

/// `studyTicket`: the ticket a run names, still live, with the reader.
async fn ticket(
    api: &Arc<Api>,
    parts: &Parts,
    book: &str,
    run: &Run,
    display: bool,
) -> Result<(Reader, Arc<Ticket>), Stop> {
    if !is_uuid(&run.operation_id) || !is_uuid(&run.preparation_id) {
        return Err(stale());
    }
    let reader = signed_in(api, parts, display).await?;
    let operations = api.study.operations();
    let found = operations.lookup(
        &reader.grant.id,
        &session(&operations, &reader),
        &run.operation_id,
        Some(book),
        Some(&run.preparation_id),
        now(),
    )?;
    let ticket = found.ok_or_else(stale)?;
    ticket.ensure_live(now())?;
    Ok((reader, ticket))
}

/// `POST …/books/{id}/intelligence/save`: one paragraph of a finished result kept as a note.
async fn save(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let selection: Save = private_request(api, call, 512).await?;
    if !is_uuid(&selection.operation_id) {
        return Err(stale());
    }
    let reader = signed_in(api, &call.parts, display).await?;
    let operations = api.study.operations();
    let mine = session(&operations, &reader);
    let found = operations.lookup(
        &reader.grant.id,
        &mine,
        &selection.operation_id,
        Some(&book),
        None,
        now(),
    )?;
    let ticket = found.ok_or_else(stale)?;
    let page = ticket.completed(now())?;
    with_book(api, &reader, &book).await?;
    let note = api
        .db(move |store| {
            ticket.save(&selection, now(), |previous| {
                store.write(|tx| {
                    let at = now();
                    plan::require_current(tx, &reader, at)?;
                    if let Some(account) = &ticket.account {
                        wordperch_intelligence::gate::check(tx, &reader.grant.id, &book, &account.choice)?;
                    }
                    let edition = wordperch_library::notes::edition_for(tx, &reader.grant.id, &book)?;
                    if edition.as_deref() != Some(ticket.edition.as_str()) {
                        return Err(Error::Failure(STALE));
                    }
                    let reading =
                        wordperch_intelligence::assistant::read_scope(tx, &reader.grant.id, &ticket.edition, &book)?;
                    if !page.authorized(&reading) {
                        return Err(Error::Failure(STALE));
                    }
                    let where_ = kept::Kept {
                        reader: &reader.grant.id,
                        book: &book,
                        edition: &ticket.edition,
                    };
                    kept::save_paragraph(tx, &where_, &page, &selection, previous, at)
                })
            })
        })
        .await?;
    let mut reply = json(StatusCode::OK, &serde_json::json!({ "noteId": note }));
    private(reply.headers_mut());
    Ok(reply)
}

/// `POST …/books/{id}/intelligence/restore`: a finished result read again, never run again.
async fn restore(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let input: Run = private_request(api, call, 512).await?;
    let (reader, ticket) = ticket(api, &call.parts, &book, &input, display).await?;
    let page = ticket.completed(now())?;
    if page.preparing || page.mode != ticket.request.mode {
        return Err(stale());
    }
    if page.mode == "quiz" && page.session.is_some() {
        let current = plan::recheck(api, &reader, &ticket, page, true).await?;
        ticket.ensure_live(now())?;
        return Ok(full(&current));
    }
    if page.mode != "explain" && page.mode != "recap" {
        return Err(stale());
    }
    let page = plan::recheck(api, &reader, &ticket, page, false).await?;
    let operations = api.study.operations();
    let again = plan::plan(api, &reader, &book, &ticket.request, &operations).await?;
    if again.proof != ticket.proof {
        return Err(stale());
    }
    ticket.ensure_live(now())?;
    Ok(full(&page))
}

/// `POST …/books/{id}/intelligence/run`: the prepared request run once, its page streamed; others wait for it.
async fn run(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let input: Run = private_request(api, call, 512).await?;
    let (reader, ticket) = ticket(api, &call.parts, &book, &input, display).await?;
    ticket.confirm(input.confirmation.as_deref(), now())?;
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, &ticket.request, &operations).await?;
    ticket.check_plan(&planned.proof, planned.dispatch, now())?;
    let first = StudyPage {
        preparing: true,
        ..StudyPage::of(&ticket.request.mode)
    };
    let api = api.clone();
    let mut reply = stream(
        first,
        Some(Box::pin(async move {
            plan::execute(&api, &reader, &book, ticket, planned).await
        })),
    );
    // Kotlin's route makes the reply private, and so does its `studyResponse`: the headers come twice.
    private(reply.headers_mut());
    Ok(reply)
}

/// `POST /books/{id}/study` and its TV twin: the page, or the preview and then the page the reader's account wrote.
async fn study(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let input: StudyRequest = call.json(4096).await?;
    let reader = reader(api, token, display).await?;
    if input.compare_to.is_some() {
        return Err(stale());
    }
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, &input, &operations).await?;
    if !planned.dispatch {
        let page = plan::start(api, &reader, &book, &planned, None).await?;
        return Ok(stream(page, None));
    }
    let (api, first) = (api.clone(), planned.preview.clone());
    Ok(stream(
        first,
        Some(Box::pin(async move {
            plan::start(&api, &reader, &book, &planned, None).await
        })),
    ))
}

/// The work a stream's last line waits for.
type Work = std::pin::Pin<Box<dyn Future<Output = Result<StudyPage, Stop>> + Send>>;

/// `studyResponse`: the first page at once, then, when there is more to come, the page the work ends with, or what
/// stopped it. A failure of Kotlin's own kind (not a reader's) ends the stream without a last line, as Kotlin's does.
fn stream(first: StudyPage, rest: Option<Work>) -> Response {
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        if writer.write_all(line(&first).as_bytes()).await.is_err() || writer.flush().await.is_err() {
            return;
        }
        let Some(rest) = rest else { return };
        let last = match rest.await {
            Ok(page) => page,
            Err(Stop::Fail(Error::Failure(code))) if code != KOTLIN_ANSWERS => StudyPage {
                message: Some(plan::account_problem(code).to_owned()),
                ..StudyPage::of("error")
            },
            Err(_) => return,
        };
        let _ = writer.write_all(line(&last).as_bytes()).await;
        let _ = writer.flush().await;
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
    response
}
