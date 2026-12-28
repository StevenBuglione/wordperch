mod plan;
mod settings;

use crate::hosts::{Cache, Operations, Ticket};
use std::sync::Arc;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::study::cache::Cache as _;
use wordperch_intelligence_api::study::operations::{Operations as _, Owner, Run, STALE, Save, Ticket as _};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_library_api::notes::Notes as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::io::AsyncWriteExt as _;
use wordperch_core::reading::shared::is_uuid;
use wordperch_intelligence_api::rules::study::{StudyPage, StudyRequest};
use wordperch_intelligence_api::study::wire::line;
use wordperch_intelligence_api::tasks::wire::{Mode, Wire};
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, token, trusted, untrusted};
use super::book::with_book;
use super::catalog::{Reader, reader};
use super::support::{json, language, private};
use super::tv::lent;
use crate::{Ports, Services};

#[derive(Debug, Default)]
pub(super) struct State<S: Services> {
    operations: Arc<Operations<S>>,
    cache: Cache<S>,
}

impl<S: Services> State<S> {
    fn operations(&self) -> Arc<Operations<S>> {
        Arc::clone(&self.operations)
    }

    pub(super) fn forget(&self, reader: &str, book: Option<&str>) -> Vec<String> {
        self.cache.forget(reader, book);
        self.operations.invalidate(reader, book, None)
    }

    pub(super) fn forget_session(&self, reader: &str, token: &str) {
        self.forget_ended(reader, &wordperch_crypto::tokens::verifier(token));
    }

    pub(super) fn forget_ended(&self, reader: &str, session: &[u8; 32]) {
        let session = self.operations.session(reader, false, session);
        self.operations.invalidate(reader, None, Some(&session));
    }
}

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
    pub(super) const fn paired(&self) -> bool {
        matches!(self, Self::Status { .. } | Self::Cancel { .. })
    }
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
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
    let reply = finish(private, result);
    Ok(if json_refused {
        super::ai::refused_json(reply)
    } else {
        reply
    })
}

pub(super) fn stale() -> Stop {
    Stop::Fail(Error::Failure(STALE))
}

fn full(value: &impl Wire) -> Response {
    let mut reply = json(StatusCode::OK, &value.wire(Mode::Full));
    private(reply.headers_mut());
    reply
}

async fn private_request<S: Services, T: serde::de::DeserializeOwned>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    maximum: usize,
) -> Result<T, Stop> {
    super::ai::trust(api, &call.parts)?;
    call.json(maximum, "invalid_question").await.map_err(super::ai::again)
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await?;
    reader(api, token, display).await
}

fn session<S: Services>(operations: &Operations<S>, reader: &Reader) -> Result<String, Stop> {
    let digest = reader.grant.session()?;
    Ok(operations.session(&reader.grant.id, reader.grant.display, &digest))
}

async fn prepare<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let input: StudyRequest = private_request(api, call, 4096).await?;
    let invalid = !input.operation_id.as_deref().is_some_and(is_uuid)
        || !["quiz", "explain", "recap"].contains(&input.mode.as_str())
        || input.session.is_some()
        || !input.picks.is_empty()
        || input.index != 0
        || input
            .choice
            .as_deref()
            .is_some_and(|c| wordperch_core::utf16::utf16_len(c) > 256);
    if invalid {
        return Err(Stop::Fail(Error::Failure("invalid_question")));
    }
    let reader = signed_in(api, &call.parts, display).await?;
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, &input, &operations, true).await?;
    if planned.dispatch {
        lent::may_ask(api, reader.device.as_deref(), planned.by_use()).await?;
    }
    let prepared = operations.prepare(
        Owner::new(&reader.grant.id, &session::<S>(&operations, &reader)?),
        &book,
        &input,
        &planned.ticket(),
        now(),
    )?;
    Ok(full(&prepared))
}

async fn status<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
    cancel: bool,
) -> Result<Response, Stop> {
    if cancel && !trusted(api, parts) {
        return Err(super::ai::again(untrusted()));
    }
    let token = token(api, parts, display).await?;
    let reader = act(api, token, display, false, |_, g, _| Ok(g.clone())).await?;
    let operations = api.study.operations();
    let mine = operations.session(&reader.id, reader.display, &reader.session()?);
    let ticket = operations.lookup(Owner::new(&reader.id, &mine), &id, None, None, now())?;
    Ok(full(&ticket.ok_or_else(stale)?.status(cancel)))
}

async fn ticket<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: &str,
    run: &Run,
    display: bool,
) -> Result<(Reader, Arc<Ticket<S>>), Stop> {
    if !is_uuid(&run.operation_id) || !is_uuid(&run.preparation_id) {
        return Err(stale());
    }
    let reader = signed_in(api, parts, display).await?;
    let operations = api.study.operations();
    let found = operations.lookup(
        Owner::new(&reader.grant.id, &session::<S>(&operations, &reader)?),
        &run.operation_id,
        Some(book),
        Some(&run.preparation_id),
        now(),
    )?;
    let ticket = found.ok_or_else(stale)?;
    ticket.ensure_live(now())?;
    Ok((reader, ticket))
}

fn still_saveable<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    reader: &Reader,
    book: &str,
    ticket: &Ticket<S>,
    page: &StudyPage,
    at: i64,
) -> wordperch_store::Result<()> {
    plan::require_current::<S>(tx, reader, at)?;
    if let Some(account) = &ticket.account() {
        S::AiLedger::check(tx, &reader.grant.id, Some(book), &account.choice)?;
    }
    let edition = S::LibraryNotes::edition_for(tx, &reader.grant.id, book)?;
    if edition.as_deref() != Some(ticket.edition()) {
        return Err(Error::Failure(STALE));
    }
    let reading = S::AiScope::read_scope::<Ports<S>>(tx, &reader.grant.id, ticket.edition(), book)?;
    if !page.authorized(&reading) {
        return Err(Error::Failure(STALE));
    }
    Ok(())
}

async fn save<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let selection: Save = private_request(api, call, 512).await?;
    if !is_uuid(&selection.operation_id) {
        return Err(stale());
    }
    let reader = signed_in(api, &call.parts, display).await?;
    let operations = api.study.operations();
    let mine = session::<S>(&operations, &reader)?;
    let found = operations.lookup(
        Owner::new(&reader.grant.id, &mine),
        &selection.operation_id,
        Some(&book),
        None,
        now(),
    )?;
    let ticket = found.ok_or_else(stale)?;
    let page = ticket.completed(now())?;
    with_book(api, &reader, &book).await?;
    let (who, about) = (reader.grant.id.clone(), book.clone());
    let language = language(&call.parts);
    let note = api
        .db(move |store| {
            ticket.save(&selection, now(), |previous| {
                store.write(|tx| {
                    let at = now();
                    still_saveable::<S>(tx, &reader, &book, &ticket, &page, at)?;
                    let where_ = wordperch_intelligence_api::study::store::Kept {
                        reader: &reader.grant.id,
                        book: &book,
                        edition: ticket.edition(),
                        language,
                    };
                    S::AiStudyStore::save_paragraph::<Ports<S>>(tx, &where_, &page, &selection, previous, at)
                })
            })
        })
        .await?;
    api.space_changed(&who, &about);
    let mut reply = json(StatusCode::OK, &serde_json::json!({ "noteId": note }));
    private(reply.headers_mut());
    Ok(reply)
}

async fn restore<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let input: Run = private_request(api, call, 512).await?;
    let (reader, ticket) = ticket(api, &call.parts, &book, &input, display).await?;
    let page = ticket.completed(now())?;
    if page.preparing || page.mode != ticket.request().mode {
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
    let again = plan::plan(api, &reader, &book, ticket.request(), &operations, false).await?;
    if again.proof != ticket.proof() {
        return Err(stale());
    }
    ticket.ensure_live(now())?;
    Ok(full(&page))
}

async fn run<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    let input: Run = private_request(api, call, 512).await?;
    let (reader, ticket) = ticket(api, &call.parts, &book, &input, display).await?;
    ticket.confirm(input.confirmation.as_deref(), now())?;
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, ticket.request(), &operations, false)
        .await?
        .said_in(language(&call.parts));
    ticket.check_plan(&planned.proof, planned.dispatch, now())?;
    if planned.dispatch {
        lent::begin(api, &reader, &input.operation_id, planned.by_use()).await?;
    }
    let first = StudyPage {
        preparing: true,
        ..StudyPage::of(&ticket.request().mode)
    };
    let api = Arc::clone(api);
    let mut reply = stream(
        first,
        Some(Box::new(move |emit| {
            Box::pin(async move { plan::execute(&api, &reader, &book, ticket, planned, &emit).await })
        })),
    );
    private(reply.headers_mut());
    Ok(reply)
}

async fn study<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let mut input: StudyRequest = call.json(4096, "invalid_question").await?;
    let reader = reader(api, token, display).await?;
    if input.compare_to.is_some() {
        return Err(stale());
    }
    if reader.device.is_some() {
        super::ask::named(&mut input.operation_id)?;
    }
    let operations = api.study.operations();
    let planned = plan::plan(api, &reader, &book, &input, &operations, false)
        .await?
        .said_in(language(&call.parts));
    if !planned.dispatch {
        let page = plan::start(api, &reader, &book, &planned, None, None).await?;
        return Ok(stream(page, None));
    }
    if let Some(operation) = &input.operation_id {
        lent::begin(api, &reader, operation, planned.by_use()).await?;
    }
    let (api, first) = (Arc::clone(api), planned.preview.clone());
    Ok(stream(
        first,
        Some(Box::new(move |emit| {
            Box::pin(async move { plan::start(&api, &reader, &book, &planned, None, Some(&emit)).await })
        })),
    ))
}

pub(super) struct SourceQuiz {
    pub(super) started: bool,
    pub(super) questions: usize,
    pub(super) answered: usize,
}

pub(super) async fn source_quiz<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    count: i32,
) -> Result<SourceQuiz, Stop> {
    let (id, asked) = (reader.grant.id.clone(), book.to_owned());
    let opened = api
        .db(move |store| store.read(|db| Ok(S::LibraryNotes::edition_for(db, &id, &asked)?)))
        .await?;
    if opened.is_none() {
        return Err(Stop::Fail(Error::Failure("study_not_ready")));
    }
    let input = StudyRequest {
        mode: "quiz".into(),
        count,
        choice: Some("source".into()),
        ..StudyRequest::default()
    };
    let planned = plan::plan(api, reader, book, &input, &api.study.operations(), false).await?;
    if planned.dispatch {
        return Err(Stop::Fail(Error::Internal(
            "a quiz from the book alone asked for an AI account",
        )));
    }
    let started = planned.fresh();
    let page = plan::start(api, reader, book, &planned, None, None).await?;
    if page.session.is_none() || page.questions.is_empty() {
        return Err(Stop::Fail(Error::Failure("study_not_ready")));
    }
    Ok(SourceQuiz {
        started,
        questions: page.questions.len(),
        answered: page.results.len(),
    })
}

type Work =
    Box<dyn FnOnce(plan::Emit) -> std::pin::Pin<Box<dyn Future<Output = Result<StudyPage, Stop>> + Send>> + Send>;

fn stream(first: StudyPage, rest: Option<Work>) -> Response {
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        if writer.write_all(line(&first).as_bytes()).await.is_err() || writer.flush().await.is_err() {
            return;
        }
        let Some(rest) = rest else { return };
        let (emit, mut partials) = tokio::sync::mpsc::unbounded_channel();
        let mut work = rest(emit);
        let ended = loop {
            tokio::select! {
                biased;
                Some(partial) = partials.recv() => {
                    drop(writer.write_all(line(&partial).as_bytes()).await);
                    drop(writer.flush().await);
                }
                ended = &mut work => break ended,
            }
        };
        while let Ok(partial) = partials.try_recv() {
            drop(writer.write_all(line(&partial).as_bytes()).await);
        }
        let last = match ended {
            Ok(page) => page,
            Err(Stop::Fail(Error::Failure(code)) | Stop::Library(code)) => plan::study_problem(code),
            Err(_) => return,
        };
        drop(writer.write_all(line(&last).as_bytes()).await);
        drop(writer.flush().await);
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

#[cfg(test)]
mod tests;
