mod gate;
mod query;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::bookmarks::Bookmarks as _;
use wordperch_library_api::highlights::Highlights as _;
use wordperch_library_api::loans::Loans as _;
use wordperch_library_api::notebook::Notebook as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_library_api::suggestions::Suggestions as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use wordperch_accounts_api::reader::Grant;
use wordperch_core::utf16;
use wordperch_library_api::highlights::ExportRequest;
use wordperch_library_api::{loans, notebook, notes, suggestions};
use wordperch_signals::hub::Forget;
use wordperch_store::Error;

use gate::{Gate, expected};
use query::{Number, Query};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, id_in, library, no_content, ok, token, trusted, untrusted};
use super::key_limit;
use super::served::sent_later;
use super::support::{language, private};
use super::{changes, chapter_names};
use crate::Services;
use crate::api::access::Token;

#[derive(Debug, Clone)]
pub(super) enum Route {
    ChangeNote(String),
    DeleteNote(String),
    NoteRevisions(String),
    RestoreNote(String),
    LeaveNote(String),
    PlaceNote(String),
    AcceptSuggestions,
    SkipSuggestion(String),
    DiscardDraft(String),
    Notebook { display: bool },
    Grade { display: bool },
    Highlights { display: bool },
    ExportLink,
    Export,
    DeleteBookmark { display: bool, id: String },
    RenewLoan(String),
    EndLoan(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    Some(match (method, local) {
        (&Method::GET, "notebook") => Route::Notebook { display: false },
        (&Method::GET, "display/notebook") => Route::Notebook { display: true },
        (&Method::POST, "notebook/review") => Route::Grade { display: false },
        (&Method::POST, "display/notebook/review") => Route::Grade { display: true },
        (&Method::GET, "highlights") => Route::Highlights { display: false },
        (&Method::GET, "display/highlights") => Route::Highlights { display: true },
        (&Method::POST, "highlights/export-link") => Route::ExportLink,
        (&Method::GET, "highlights/export") => Route::Export,
        (&Method::POST, "notes/suggestions/accept") => Route::AcceptSuggestions,
        _ => return with_id(method, local),
    })
}

fn with_id(method: &Method, local: &str) -> Option<Route> {
    let segment = super::segment;
    if let Some(rest) = local.strip_prefix("notes/") {
        if let Some(id) = rest.strip_prefix("suggestions/").and_then(|r| r.strip_suffix("/skip")) {
            return (*method == Method::POST).then(|| segment(id).map(Route::SkipSuggestion))?;
        }
        let (note, action) = rest.split_once('/').unwrap_or((rest, ""));
        let note = segment(note)?;
        return Some(match (method, action) {
            (&Method::PATCH, "") => Route::ChangeNote(note),
            (&Method::DELETE, "") => Route::DeleteNote(note),
            (&Method::GET, "revisions") => Route::NoteRevisions(note),
            (&Method::POST, "restore") => Route::RestoreNote(note),
            (&Method::POST, "leave") => Route::LeaveNote(note),
            (&Method::POST, "place") => Route::PlaceNote(note),
            _ => return None,
        });
    }
    if let Some(rest) = local.strip_prefix("loans/") {
        return match (method, rest.strip_suffix("/renew")) {
            (&Method::POST, Some(id)) => segment(id).map(Route::RenewLoan),
            (&Method::DELETE, None) => segment(rest).map(Route::EndLoan),
            _ => None,
        };
    }
    if *method != Method::DELETE {
        return None;
    }
    if let Some(id) = local.strip_prefix("note-drafts/") {
        return segment(id).map(Route::DiscardDraft);
    }
    let (display, id) = match local.strip_prefix("display/bookmarks/") {
        Some(id) => (true, id),
        None => (false, local.strip_prefix("bookmarks/")?),
    };
    segment(id).map(|id| Route::DeleteBookmark { display, id })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::ChangeNote(id) => (Private::Before, change_note(api, &mut call, id).await),
        Route::DeleteNote(id) => (Private::After, delete_note(api, &call.parts, id).await),
        Route::NoteRevisions(id) => (Private::Before, revisions(api, &call.parts, id).await),
        Route::RestoreNote(id) => (Private::Before, restore_note(api, &mut call, id).await),
        Route::LeaveNote(id) => (Private::After, leave_note(api, &call.parts, id).await),
        Route::PlaceNote(id) => (Private::Before, place_note(api, &mut call, id).await),
        Route::AcceptSuggestions => (Private::Before, accept(api, &mut call).await),
        Route::SkipSuggestion(id) => (Private::After, skip(api, &call.parts, id).await),
        Route::DiscardDraft(id) => (Private::After, discard_draft(api, &call.parts, id).await),
        Route::Notebook { display } => (Private::Before, notebook(api, &call.parts, display).await),
        Route::Grade { display } => (Private::Before, grade(api, &mut call, display).await),
        Route::Highlights { display } => (Private::Before, highlights(api, &call.parts, display).await),
        Route::ExportLink => (Private::After, export_link(api, &mut call).await),
        Route::Export => (Private::After, export(api, &call.parts).await),
        Route::DeleteBookmark { display, id } => (Private::After, delete_bookmark(api, &call.parts, display, id).await),
        Route::RenewLoan(id) => (Private::Before, renew_loan(api, &call.parts, id).await),
        Route::EndLoan(id) => (Private::After, end_loan(api, &call.parts, id).await),
    };
    Ok(finish(private, result))
}

async fn write_allowed<S: Services>(api: &Api<S>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(library(api).await)
}

fn path_id(id: &str, code: &'static str) -> Result<(), Stop> {
    early(id_in(id, 36..=36, code))
}

async fn act<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    gate: Gate,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (grant, done) = api
        .db(move |store| {
            let now = wordperch_store::now();
            if !write {
                let read = |db: &Connection, grant: &Grant, _: String| {
                    gate.passed::<S>(db, grant)?;
                    block(db, grant, now)
                };
                return S::AccountsReader::reading(store, token.as_deref(), display, now, read);
            }
            let check = |db: &Connection, grant: &Grant, _: String| gate.passed::<S>(db, grant);
            let (grant, ()) = S::AccountsReader::reading(store, token.as_deref(), display, now, check)?;
            let done = S::AccountsReader::account(store, &grant, write, now, |db| block(db, &grant, now))?;
            Ok((grant, done))
        })
        .await
        .map_err(|refused| {
            if write {
                sent_later(refused.into())
            } else {
                refused.into()
            }
        })?;
    changes::by(&grant.id);
    Ok(done)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NoteChange {
    body: String,
    #[serde(default)]
    expected_revision: Option<i32>,
}

async fn change_note<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let change: NoteChange = call.json(16_000, "invalid_note").await?;
    let token = token(api, &call.parts, false).await?;
    let gate = Gate {
        expected: expected(&call.parts, "X-WordPerch-Reader"),
        ..Gate::default()
    };
    let limit = key_limit::of_request(api, &call.parts).await?;
    let (reader, note) = act(api, token, false, gate, true, move |db, g, now| {
        limit.checks::<S>(db, "note_not_found", |db| S::LibraryNotes::book_of(db, &id))?;
        let note = S::LibraryNotes::change(db, &g.id, &id, &change.body, now, change.expected_revision)?;
        Ok((g.id.clone(), note))
    })
    .await?;
    api.space_changed(&reader, &note.book_id);
    Ok(ok(&note))
}

async fn delete_note<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let revision = Query::of(parts).revision()?;
    let token = token(api, parts, false).await?;
    let gate = Gate {
        expected: expected(parts, "X-WordPerch-Reader"),
        ..Gate::default()
    };
    let limit = key_limit::of_request(api, parts).await?;
    let (reader, note, mut texts) = act(api, token, false, gate, true, move |db, g, _| {
        limit.checks::<S>(db, "note_not_found", |db| S::LibraryNotes::book_of(db, &id))?;
        let note = S::LibraryNotes::one(db, &g.id, &id)?.map(|(note, _)| note);
        let mut wordings = Vec::new();
        if note.is_some() {
            let kept = S::LibraryNotes::revisions(db, &g.id, &id)?.revisions;
            wordings.extend(kept.into_iter().map(|revision| revision.body));
        }
        S::LibraryNotes::delete(db, &g.id, &id, revision)?;
        Ok((g.id.clone(), note, wordings))
    })
    .await?;
    if let Some(note) = note {
        texts.extend([note.id, note.body]);
        wordperch_signals::hub::forget(Forget::Mention {
            reader: reader.clone(),
            texts,
        });
        let book = note.book_id;
        api.space_changed(&reader, &book);
    }
    Ok(no_content())
}

async fn revisions<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    early(library(api).await)?;
    path_id(&id, "note_not_found")?;
    let token = token(api, parts, false).await?;
    let limit = key_limit::of_request(api, parts).await?;
    let revisions = act(api, token, false, Gate::default(), false, move |db, g, _| {
        limit.checks::<S>(db, "note_not_found", |db| S::LibraryNotes::book_of(db, &id))?;
        S::LibraryNotes::revisions(db, &g.id, &id)
    })
    .await?;
    Ok(ok(&revisions))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Restore {
    revision: i32,
    expected_revision: i32,
}

async fn restore_note<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let restore: Restore = call.json(1_000, "invalid_note").await?;
    let token = token(api, &call.parts, false).await?;
    let (reader, note) = act(api, token, false, Gate::default(), true, move |db, g, now| {
        let note = S::LibraryNotes::restore(db, &g.id, &id, restore.revision, restore.expected_revision, now)?;
        Ok((g.id.clone(), note))
    })
    .await?;
    api.space_changed(&reader, &note.book_id);
    Ok(ok(&note))
}

async fn leave_note<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, _| {
        S::LibraryNotes::leave(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

async fn place_note<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let place: notes::Place = call.json(2_000, "invalid_note").await?;
    let token = token(api, &call.parts, false).await?;
    let (reader, note) = act(api, token, false, Gate::default(), true, move |db, g, now| {
        let book = S::LibraryNotes::book_of(db, &id)?;
        let edition = S::LibraryNotes::edition_for(db, &g.id, &book)?.ok_or(Error::Failure("note_not_found"))?;
        let note = S::LibraryNotes::place(db, &g.id, &id, &edition, &place, now)?;
        Ok((g.id.clone(), note))
    })
    .await?;
    api.space_changed(&reader, &note.book_id);
    Ok(ok(&note))
}

async fn accept<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let request: suggestions::Accept = call.json(16_000, "invalid_note").await?;
    let token = token(api, &call.parts, false).await?;
    let (reader, accepted) = act(api, token, false, Gate::default(), true, move |db, g, now| {
        Ok((g.id.clone(), S::LibrarySuggestions::accept(db, &g.id, &request, now)?))
    })
    .await?;
    let books: std::collections::BTreeSet<&str> = accepted.changed.iter().map(|note| note.book_id.as_str()).collect();
    for book in books {
        api.space_changed(&reader, book);
    }
    Ok(ok(&accepted))
}

async fn skip<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "suggestion_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, now| {
        S::LibrarySuggestions::skip(db, &g.id, &id, now)
    })
    .await?;
    Ok(no_content())
}

async fn discard_draft<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, _| {
        Ok(S::LibraryNotes::discard_draft(db, &g.id, &id)?)
    })
    .await?;
    Ok(no_content())
}

async fn notebook<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let query = Query::of(parts);
    let before = query.get("before");
    let number = query.number("before");
    let after = query.get("afterId").map(str::to_owned);
    let refused = before.is_some() != after.is_some()
        || number == Number::Invalid
        || after
            .as_deref()
            .is_some_and(|a| !(1..=256).contains(&utf16::utf16_len(a)));
    let (first, language) = (before.is_none(), language(parts));
    let limit = key_limit::of_request(api, parts).await?;
    let (mut page, editions) = super::account::personal(api, parts, display, false, move |db, g, now| {
        if refused {
            return Err(Error::Failure("invalid_catalog_query"));
        }
        let until = match number {
            Number::Is(n) => n,
            Number::Absent | Number::Invalid => i64::MAX,
        };
        let kept = limit.kept::<S>(db, &g.id)?;
        let span = notebook::Span {
            limit: 61,
            before: until,
            after: after.as_deref().unwrap_or_default(),
        };
        let mut notes = S::LibraryNotebook::entries(db, &g.id, span, now, kept.books())?;
        let more = notes.len() > 60;
        notes.truncate(60);
        let notes = notes.into_iter().map(|note| note.said_in(language)).collect::<Vec<_>>();
        let forms = if !display && first {
            S::LibraryNotebook::forms()
        } else {
            serde_json::json!({})
        };
        let editions = chapter_names::editions::<S>(db, &g.id, notes.iter().filter_map(|note| note.book_id.as_ref()))?;
        Ok((notebook::Page { notes, more, forms }, editions))
    })
    .await?;
    chapter_names::kept_notes(api, &editions, &mut page.notes).await;
    Ok(ok(&page))
}

async fn grade<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let grade: notebook::Grade = call.json(512, "invalid_card_grade").await?;
    let header = if display {
        "X-WordPerch-Display"
    } else {
        "X-WordPerch-Reader"
    };
    let gate = Gate {
        expected: expected(&call.parts, header),
        ..Gate::default()
    };
    let token = token(api, &call.parts, display).await?;
    let (reader, book, review) = act(api, token, display, gate, true, move |db, g, now| {
        let book = S::LibraryNotebook::book_of_review(db, &g.id, &grade.review_id)?;
        Ok((g.id.clone(), book, S::LibraryNotebook::grade(db, &g.id, &grade, now)?))
    })
    .await?;
    if let Some(book) = book {
        api.space_changed(&reader, &book);
    }
    Ok(ok(&review))
}

async fn highlights<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    early(library(api).await)?;
    let query = Query::of(parts);
    let cursor = query.get("cursor").map(str::to_owned);
    let filter = query.filter()?;
    let token = token(api, parts, display).await?;
    let checked = S::LibraryHighlights::filter_checked(&filter);
    let gate = Gate {
        refusal: checked.is_err().then_some("invalid_highlight_query"),
        ..Gate::default()
    };
    let limit = key_limit::of_request(api, parts).await?;
    let mut page = act(api, token, display, gate, false, move |db, g, _| {
        let kept = limit.kept::<S>(db, &g.id)?;
        S::LibraryHighlights::page(db, &g.id, &checked?, cursor.as_deref(), kept.books())
    })
    .await?;
    chapter_names::highlights(api, &mut page.highlights).await;
    let language = language(parts);
    for highlight in &mut page.highlights {
        highlight.book_title = wordperch_core::gone::said(std::mem::take(&mut highlight.book_title), language);
    }
    Ok(ok(&page))
}

static TICKETS: LazyLock<Mutex<HashMap<String, Ticket>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

type Ticket = (String, i64, ExportRequest);

fn tickets() -> std::sync::MutexGuard<'static, HashMap<String, Ticket>> {
    TICKETS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Serialize)]
struct ExportLink {
    path: String,
}

async fn export_link<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let request: ExportRequest = call.json(2_000, "invalid_export").await?;
    let checked = ExportRequest {
        language: language(&call.parts),
        ..S::LibraryHighlights::export_request_checked(&request)?
    };
    let token = token(api, &call.parts, false).await?;
    let reader = api
        .db(move |store| {
            let now = wordperch_store::now();
            S::AccountsReader::signed_in(store, token.as_deref(), false, now).map(|g| (g.id, now))
        })
        .await?;
    let (principal, now) = reader;
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|e| Stop::Fail(Error::Random(e.to_string())))?;
    {
        let mut tickets = tickets();
        tickets.retain(|_, (_, expires, _)| *expires >= now);
        tickets.insert(ticket.clone(), (principal, now + 300, checked));
    }
    Ok(ok(&ExportLink {
        path: format!("api/v2/highlights/export?ticket={ticket}"),
    }))
}

async fn export<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    early(library(api).await)?;
    let query = Query::of(parts);
    let ticket = super::access::ticket(&parts.uri);
    let (bytes, name) = if let Some(ticket) = ticket {
        let (principal, expires, request) = tickets()
            .remove(&ticket)
            .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
        let now = wordperch_store::now();
        if expires < now {
            return Err(Stop::Fail(Error::Failure("sign_in_required")));
        }
        api.db(move |store| store.read(|db| S::LibraryHighlights::file(db, &principal, &request, now, None)))
            .await?
    } else {
        let filter = query.filter()?;
        let format = query.get("format").unwrap_or("markdown").to_owned();
        let language = language(parts);
        let token = token(api, parts, false).await?;
        let limit = key_limit::of_request(api, parts).await?;
        api.db(move |store| {
            let now = wordperch_store::now();
            let grant = S::AccountsReader::signed_in(store, token.as_deref(), false, now)?;
            let request = S::LibraryHighlights::export_request_checked(&ExportRequest {
                format,
                filter,
                language,
            })?;
            store.read(|db| {
                let kept = limit.kept::<S>(db, &grant.id)?;
                S::LibraryHighlights::file(db, &grant.id, &request, now, kept.books())
            })
        })
        .await?
    };
    let kind = if std::path::Path::new(&name).extension().is_some_and(|e| e == "csv") {
        "text/csv; charset=utf-8"
    } else {
        "text/markdown; charset=utf-8"
    };
    let mut reply = Body::from(bytes).into_response();
    let headers = reply.headers_mut();
    private(headers);
    if let Ok(disposition) = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, disposition);
    }
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    Ok(reply)
}

async fn delete_bookmark<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    let token = token(api, parts, display).await?;
    id_in(&id, 36..=36, "bookmark_not_found")?;
    let limit = key_limit::of_request(api, parts).await?;
    act(api, token, display, Gate::default(), true, move |db, g, _| {
        limit.checks::<S>(db, "bookmark_not_found", |db| {
            S::LibraryBookmarks::book_of(db, &g.id, &id)
        })?;
        S::LibraryBookmarks::delete(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Borrowed {
    pub(super) id: String,
    pub(super) lender: String,
    pub(super) due_at: i64,
    pub(super) can_renew: bool,
}

async fn renew_loan<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    path_id(&id, "loan_not_found")?;
    let token = token(api, parts, false).await?;
    let loan = act(api, token, false, Gate::default(), true, move |db, g, now| {
        let open = S::LibraryLoans::by_id(db, &id, now)?
            .filter(|l| l.borrower == g.id)
            .ok_or(Error::Failure("loan_not_found"))?;
        let renewed = S::LibraryLoans::renew(db, &open)?;
        Ok(Borrowed {
            lender: S::LibraryLoans::reader_name(db, &renewed.lender)?,
            id: renewed.id,
            due_at: renewed.due_at,
            can_renew: false,
        })
    })
    .await?;
    Ok(ok(&loan))
}

async fn end_loan<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "loan_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, now| {
        let open = S::LibraryLoans::by_id(db, &id, now)?.ok_or(Error::Failure("loan_not_found"))?;
        let reason = if open.borrower == g.id {
            loans::Reason::Returned
        } else if open.lender == g.id {
            loans::Reason::Recalled
        } else {
            return Err(Error::Failure("loan_not_found"));
        };
        S::LibraryLoans::end(db, &open, reason, now)
    })
    .await?;
    Ok(no_content())
}
