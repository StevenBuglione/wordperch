//! A reader's notes, notebook, highlights, bookmarks and loans once they exist (Kotlin `content/CatalogRoutes.kt`
//! and `display/DisplayRoutes.kt`): editing, restoring, placing and deleting notes, the notebook's suggestions and
//! flashcard grades, the highlights view and its export, deleting a bookmark, and renewing or ending a loan. The
//! notebook, highlights, grades and bookmark deletion have their paired-TV twins.
//!
//! Every route refuses in Kotlin's order, with the private headers once or twice as Kotlin sends them (see
//! [`Private`]). Making a note, bookmark or draft stays in Kotlin: it may prepare the book. So do routes that need
//! the reader's Kavita libraries (the suggestions list, drafts list, per-book lists and lending).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::{Connection, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use wordperch_accounts::Error;
use wordperch_accounts::reader::{self, Grant};
use wordperch_domain::kotlin;
use wordperch_library::highlights::{self, ExportRequest, Filter};
use wordperch_library::{bookmarks, loans, notebook, notes, suggestions};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, id_in, library, no_content, ok, token, trusted, untrusted};
use super::support::private;

/// One route, by method and path. `display` is the paired-TV twin.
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

/// `local` is the path after `/api/v2/`.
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

/// The routes with an ID in their path.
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

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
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
    finish(call, private, result)
}

/// Kotlin's `trustedMutation`, then `active()`: both refuse before a reply is private.
async fn write_allowed(api: &Api, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(library(api).await)
}

/// A note, draft, bookmark, suggestion or loan ID in the path: 36 characters, else 404 before anything is read.
fn path_id(id: &str, code: &'static str) -> Result<(), Stop> {
    early(id_in(id, 36..=36, code))
}

/// What a route checks between finding the reader and reading or writing for them.
#[derive(Default)]
struct Gate {
    /// The `X-WordPerch-Reader` (or for a TV, `X-WordPerch-Display`) header: the reader (or TV) the device expects.
    expected: Option<Vec<u8>>,
    /// A refusal Kotlin makes once the reader is found, such as a query that doesn't check.
    refusal: Option<&'static str>,
}

/// An expected-owner header, if the request has one.
fn expected(parts: &Parts, name: &str) -> Option<Vec<u8>> {
    parts.headers.get(name).map(|v| v.as_bytes().to_vec())
}

/// Kotlin's `grant` or `displayGrant`, the route's [`Gate`], then `block` once the reader is still signed in the
/// same way: on a read connection, or with `write` in one transaction.
async fn act<T: Send + 'static>(
    api: &Arc<Api>,
    token: Option<String>,
    display: bool,
    gate: Gate,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    Ok(api
        .db(move |store| {
            let now = wordperch_accounts::now();
            let grant = reader::signed_in(store, token.as_deref(), display, now)?;
            if let Some(expected) = gate.expected {
                let owner = if display {
                    store
                        .read(|db| -> wordperch_accounts::Result<Option<String>> {
                            Ok(db
                                .query_row(
                                    "SELECT id FROM display_device WHERE verifier=?",
                                    [grant.digest.as_slice()],
                                    |r| r.get(0),
                                )
                                .optional()?)
                        })?
                        .ok_or(Error::Failure("sign_in_required"))?
                } else {
                    grant.id.clone()
                };
                if expected != owner.as_bytes() {
                    return Err(Error::Failure("checkpoint_reader_changed"));
                }
            }
            if let Some(code) = gate.refusal {
                return Err(Error::Failure(code));
            }
            reader::account(store, &grant, write, now, |db| block(db, &grant, now))
        })
        .await?)
}

/// A query parameter read as Kotlin's `toLongOrNull` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Number {
    Absent,
    Invalid,
    Is(i64),
}

/// A request's query parameters as Ktor reads them: decoded (`+` is a space in values), a name without `=` has no
/// value, the first value counts. A query Rust can't decode as Ktor does goes to Kotlin.
struct Query(Vec<(String, String)>);

impl Query {
    fn of(parts: &Parts) -> Result<Self, Stop> {
        let decode = |raw: &str| {
            percent_encoding::percent_decode_str(raw)
                .decode_utf8()
                .map(std::borrow::Cow::into_owned)
                .map_err(|_| Stop::Forward)
        };
        let mut out = Vec::new();
        for pair in parts.uri.query().unwrap_or_default().split('&') {
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            out.push((decode(name)?, decode(&value.replace('+', " "))?));
        }
        Ok(Self(out))
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// A number as Kotlin's `toLongOrNull` reads it; digits of other scripts go to Kotlin.
    fn number(&self, name: &str) -> Result<Number, Stop> {
        Ok(match self.get(name).map(kotlin::to_long) {
            None => Number::Absent,
            Some(Err(_)) => return Err(Stop::Forward),
            Some(Ok(None)) => Number::Invalid,
            Some(Ok(Some(n))) => Number::Is(n),
        })
    }

    /// Kotlin's `highlightFilter`: `from` and `to` must be numbers (422).
    fn filter(&self) -> Result<Filter, Stop> {
        let seconds = |name| match self.number(name)? {
            Number::Invalid => Err(Stop::Fail(Error::Failure("invalid_highlight_query"))),
            Number::Is(n) => Ok(Some(n)),
            Number::Absent => Ok(None),
        };
        let given = |name| self.get(name).filter(|v| !v.is_empty()).map(str::to_owned);
        Ok(Filter {
            q: self.get("q").unwrap_or_default().to_owned(),
            book: given("book"),
            tag: given("tag"),
            from: seconds("from")?,
            to: seconds("to")?,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NoteChange {
    body: String,
    #[serde(default)]
    expected_revision: Option<i32>,
}

async fn change_note(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let change: NoteChange = call.json(16_000).await?;
    let token = token(api, &call.parts, false).await?;
    let gate = Gate {
        expected: expected(&call.parts, "X-WordPerch-Reader"),
        ..Gate::default()
    };
    let note = act(api, token, false, gate, true, move |db, g, now| {
        notes::change(db, &g.id, &id, &change.body, now, change.expected_revision)
    })
    .await?;
    Ok(ok(&note))
}

async fn delete_note(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let token = token(api, parts, false).await?;
    let gate = Gate {
        expected: expected(parts, "X-WordPerch-Reader"),
        ..Gate::default()
    };
    act(api, token, false, gate, true, move |db, g, _| {
        notes::delete(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

async fn revisions(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    early(library(api).await)?;
    path_id(&id, "note_not_found")?;
    let token = token(api, parts, false).await?;
    let revisions = act(api, token, false, Gate::default(), false, move |db, g, _| {
        notes::revisions(db, &g.id, &id)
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

async fn restore_note(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let restore: Restore = call.json(1_000).await?;
    let token = token(api, &call.parts, false).await?;
    let note = act(api, token, false, Gate::default(), true, move |db, g, now| {
        notes::restore(db, &g.id, &id, restore.revision, restore.expected_revision, now)
    })
    .await?;
    Ok(ok(&note))
}

async fn leave_note(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, _| {
        notes::leave(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

async fn place_note(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    path_id(&id, "note_not_found")?;
    let place: notes::Place = call.json(2_000).await?;
    let token = token(api, &call.parts, false).await?;
    let note = act(api, token, false, Gate::default(), true, move |db, g, now| {
        let book = notes::book_of(db, &id)?;
        let edition = notes::newest_edition(db, &book, &g.id)?.ok_or(Error::Failure("note_not_found"))?;
        notes::place(db, &g.id, &id, &edition, &place, now)
    })
    .await?;
    Ok(ok(&note))
}

async fn accept(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let request: suggestions::Accept = call.json(16_000).await?;
    let token = token(api, &call.parts, false).await?;
    let accepted = act(api, token, false, Gate::default(), true, move |db, g, now| {
        suggestions::accept(db, &g.id, &request, now)
    })
    .await?;
    Ok(ok(&accepted))
}

async fn skip(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "suggestion_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, now| {
        suggestions::skip(db, &g.id, &id, now)
    })
    .await?;
    Ok(no_content())
}

async fn discard_draft(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "note_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, _| {
        Ok(notes::discard_draft(db, &g.id, &id)?)
    })
    .await?;
    Ok(no_content())
}

/// The notebook, a page at a time: `before` and `afterId` come together, from the last entry of the page before.
async fn notebook(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    early(library(api).await)?;
    let query = Query::of(parts)?;
    let before = query.get("before");
    let number = query.number("before")?;
    let after = query.get("afterId").map(str::to_owned);
    let refused = before.is_some() != after.is_some()
        || number == Number::Invalid
        || after
            .as_deref()
            .is_some_and(|a| !(1..=256).contains(&kotlin::utf16_len(a)));
    let gate = Gate {
        refusal: refused.then_some("invalid_catalog_query"),
        ..Gate::default()
    };
    let first = before.is_none();
    let token = token(api, parts, display).await?;
    let page = act(api, token, display, gate, false, move |db, g, now| {
        let until = match number {
            Number::Is(n) => n,
            Number::Absent | Number::Invalid => i64::MAX,
        };
        let mut notes = notebook::entries(db, &g.id, 61, until, after.as_deref().unwrap_or_default(), now)?;
        let more = notes.len() > 60;
        notes.truncate(60);
        let forms = if !display && first {
            notebook::forms()
        } else {
            serde_json::json!({})
        };
        Ok(notebook::Page { notes, more, forms })
    })
    .await?;
    Ok(ok(&page))
}

async fn grade(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let grade: notebook::Grade = call.json(512).await?;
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
    let review = act(api, token, display, gate, true, move |db, g, now| {
        notebook::grade(db, &g.id, &grade, now)
    })
    .await?;
    Ok(ok(&review))
}

async fn highlights(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    early(library(api).await)?;
    let query = Query::of(parts)?;
    let cursor = query.get("cursor").map(str::to_owned);
    if cursor.as_deref().is_some_and(|c| !highlights::cursor_readable(c)) {
        return Err(Stop::Forward);
    }
    let filter = query.filter()?;
    let token = token(api, parts, display).await?;
    let checked = filter.checked();
    let gate = Gate {
        refusal: checked.is_err().then_some("invalid_highlight_query"),
        ..Gate::default()
    };
    let page = act(api, token, display, gate, false, move |db, g, _| {
        highlights::page(db, &g.id, &checked?, cursor.as_deref())
    })
    .await?;
    Ok(ok(&page))
}

/// One-use links to a highlights export, five minutes each (Kotlin's `highlightTickets`). A link Kotlin issued is
/// not here, and its request goes to Kotlin.
static TICKETS: LazyLock<Mutex<HashMap<String, Ticket>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A link's reader, when it expires, and what it exports.
type Ticket = (String, i64, ExportRequest);

fn tickets() -> std::sync::MutexGuard<'static, HashMap<String, Ticket>> {
    TICKETS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `ExportLink`.
#[derive(Serialize)]
struct ExportLink {
    path: String,
}

async fn export_link(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    write_allowed(api, &call.parts).await?;
    let request: ExportRequest = call.json(2_000).await?;
    let checked = request.checked()?;
    let token = token(api, &call.parts, false).await?;
    // Only the reader: Kotlin's link doesn't check the session is still current.
    let reader = api
        .db(move |store| {
            let now = wordperch_accounts::now();
            reader::signed_in(store, token.as_deref(), false, now).map(|g| (g.id, now))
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

/// The export file, by a one-use link or for the signed-in reader with the filter in the query.
async fn export(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    early(library(api).await)?;
    let query = Query::of(parts)?;
    let ticket = query.get("ticket").filter(|t| kotlin::utf16_len(t) == 43);
    let (bytes, name) = if let Some(ticket) = ticket {
        let (principal, expires, request) = tickets().remove(ticket).ok_or(Stop::Forward)?;
        let now = wordperch_accounts::now();
        if expires < now {
            return Err(Stop::Fail(Error::Failure("sign_in_required")));
        }
        api.db(move |store| store.read(|db| highlights::file(db, &principal, &request, now)))
            .await?
    } else {
        let filter = query.filter()?;
        let format = query.get("format").unwrap_or("markdown").to_owned();
        let token = token(api, parts, false).await?;
        api.db(move |store| {
            let now = wordperch_accounts::now();
            let grant = reader::signed_in(store, token.as_deref(), false, now)?;
            let request = ExportRequest { format, filter }.checked()?;
            store.read(|db| highlights::file(db, &grant.id, &request, now))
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

async fn delete_bookmark(api: &Arc<Api>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    // A TV's cookie is checked before the ID.
    let token = token(api, parts, display).await?;
    id_in(&id, 36..=36, "bookmark_not_found")?;
    act(api, token, display, Gate::default(), true, move |db, g, _| {
        bookmarks::delete(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

/// `BorrowedLoan`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Borrowed {
    id: String,
    lender: String,
    due_at: i64,
    can_renew: bool,
}

async fn renew_loan(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    path_id(&id, "loan_not_found")?;
    let token = token(api, parts, false).await?;
    let loan = act(api, token, false, Gate::default(), true, move |db, g, now| {
        let open = loans::by_id(db, &id, now)?
            .filter(|l| l.borrower == g.id)
            .ok_or(Error::Failure("loan_not_found"))?;
        let renewed = loans::renew(db, &open)?;
        Ok(Borrowed {
            lender: loans::reader_name(db, &renewed.lender)?,
            id: renewed.id,
            due_at: renewed.due_at,
            can_renew: false,
        })
    })
    .await?;
    Ok(ok(&loan))
}

async fn end_loan(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    write_allowed(api, parts).await?;
    id_in(&id, 36..=36, "loan_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, Gate::default(), true, move |db, g, now| {
        let open = loans::by_id(db, &id, now)?.ok_or(Error::Failure("loan_not_found"))?;
        let reason = if open.borrower == g.id {
            loans::Reason::Returned
        } else if open.lender == g.id {
            loans::Reason::Recalled
        } else {
            return Err(Error::Failure("loan_not_found"));
        };
        loans::end(db, &open, reason, now)
    })
    .await?;
    Ok(no_content())
}
