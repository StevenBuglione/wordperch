//! A reader's own things in one book, behind the per-book access check (Kotlin `Library.withBook`): its notes,
//! bookmarks, notes waiting for review and loans, and marking, starting over, correcting a finish, feedback about it
//! and its Kavita reading lists (`content/CatalogRoutes.kt`, `display/DisplayRoutes.kt`, `library/AccountRoutes.kt`).
//! Making a note, a TV's draft or a bookmark is here too, for a book that has an edition already.
//!
//! A book with no edition yet goes to Kotlin before anything is read or written: making one prepares the book first
//! (M6). A book another reader lent this one goes to Kotlin as it does for the reading routes ([`with_book`]),
//! except for its loans, which are read from the database alone. Every route refuses in Kotlin's order, with the
//! private headers once or twice as Kotlin sends them (see [`Private`]).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wordperch_accounts::reader::Grant;
use wordperch_accounts::{Error, now};
use wordperch_domain::kotlin;
use wordperch_library::catalog::query;
use wordperch_library::catalog::text::WHOLE_SERIES;
use wordperch_library::{bookmarks, loans, notebook, notes};
use wordperch_reading::{feedback, marks, stats};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::annotations::Borrowed;
use super::book::{opens_own, with_book};
use super::catalog::{Reader, Upstream, library_failed, reader, scheduled, with_upstream};
use super::lists::{is_book, summaries, upstream_of};
use super::support::private_json;

/// One route, by method and path. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Notes { display: bool, book: String },
    AddNote { display: bool, book: String },
    NoteReviews(String),
    NoteDraft(String),
    Bookmarks { display: bool, book: String },
    AddBookmark { display: bool, book: String },
    Loans(String),
    Lend(String),
    Mark { display: bool, book: String },
    StartOver { display: bool, book: String },
    Finish,
    Feedback { display: bool },
    AddToList(String),
    RemoveFromList { book: String, list: String },
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    if let Some(rest) = rest.strip_prefix("me/") {
        return mine(method, rest, display);
    }
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::GET, "notes") => Route::Notes { display, book },
        (&Method::POST, "notes") => Route::AddNote { display, book },
        (&Method::GET, "notes/review") if !display => Route::NoteReviews(book),
        (&Method::POST, "note-drafts") if display => Route::NoteDraft(book),
        (&Method::GET, "bookmarks") => Route::Bookmarks { display, book },
        (&Method::POST, "bookmarks") => Route::AddBookmark { display, book },
        (&Method::GET, "loans") if !display => Route::Loans(book),
        (&Method::POST, "loans") if !display => Route::Lend(book),
        _ => return None,
    })
}

/// The routes under `me/` (or a TV's `display/me/`).
fn mine(method: &Method, rest: &str, display: bool) -> Option<Route> {
    match (method, rest) {
        (&Method::POST, "stats/finishes") if !display => return Some(Route::Finish),
        (&Method::POST, "feedback") => return Some(Route::Feedback { display }),
        _ => {}
    }
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::PUT, "marks") => Route::Mark { display, book },
        (&Method::POST, "start-over") => Route::StartOver { display, book },
        (&Method::POST, "lists") if !display => Route::AddToList(book),
        (&Method::DELETE, list) if !display => Route::RemoveFromList {
            book,
            list: super::segment(list.strip_prefix("lists/")?)?,
        },
        _ => return None,
    })
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let c = &mut call;
    let (private, result) = match route {
        Route::Notes { display, book } => (Private::Before, book_notes(api, &c.parts, display, book).await),
        Route::AddNote { display, book } => (Private::Before, add_note(api, c, display, book).await),
        Route::NoteReviews(book) => (Private::Before, reviews(api, &c.parts, book).await),
        Route::NoteDraft(book) => (Private::Before, add_draft(api, c, book).await),
        Route::Bookmarks { display, book } => (Private::Before, book_bookmarks(api, &c.parts, display, book).await),
        Route::AddBookmark { display, book } => (Private::Before, add_bookmark(api, c, display, book).await),
        Route::Loans(book) => (Private::Before, book_loans(api, &c.parts, book).await),
        Route::Lend(book) => (Private::Before, lend(api, c, book).await),
        Route::Mark { display, book } => (Private::Before, mark(api, c, display, book).await),
        Route::StartOver { display, book } => (Private::After, start_over(api, &c.parts, display, book).await),
        Route::Finish => (Private::Before, change_finish(api, c).await),
        Route::Feedback { display } => (Private::Before, send_feedback(api, c, display).await),
        Route::AddToList(book) => (Private::Before, add_to_list(api, c, book).await),
        Route::RemoveFromList { book, list } => (Private::Before, remove_from_list(api, &c.parts, book, list).await),
    };
    finish(call, private, result)
}

/// The reader (or TV) a book route signs in: the library must be served and a TV's cookie well formed before the
/// reply is private, then `grant(token)` or `displayGrant(token)`.
async fn signed_in(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = early(token(api, parts, display).await)?;
    reader(api, token, display).await
}

/// Kotlin's closing step for a book: `block` on one connection (one transaction with `write`) once the reader is
/// still signed in the same way.
async fn in_book<T: Send + 'static>(
    api: &Arc<Api>,
    reader: &Reader,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let grant = reader.grant.clone();
    Ok(api
        .db(move |store| {
            let now = now();
            wordperch_accounts::reader::account(store, &grant, write, now, |db| block(db, &grant, now))
        })
        .await?)
}

fn created<T: Serialize>(value: &T) -> Response {
    private_json(StatusCode::CREATED, value)
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// `GET /books/{id}/notes` and its TV twin: the reader's notes in the book, with the forms their app offers.
async fn book_notes(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let listed = in_book(api, &reader, false, move |db, g, _| {
        Ok(notes::for_book(db, &g.id, &book)?)
    })
    .await?;
    Ok(ok(&json!({ "notes": listed, "forms": notebook::forms() })))
}

/// `GET /books/{id}/notes/review`: notes a replaced book file lost the passage of, with the closest spots.
async fn reviews(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    with_book(api, &reader, &book).await?;
    let found = in_book(api, &reader, false, move |db, g, _| {
        Ok(match notes::newest_edition(db, &book, &g.id)? {
            None => Vec::new(),
            Some(edition) => notes::reviews(db, &g.id, &book, &edition)?,
        })
    })
    .await?;
    Ok(ok(&json!({ "reviews": found })))
}

/// `GET /books/{id}/bookmarks` and its TV twin.
async fn book_bookmarks(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let listed = in_book(api, &reader, false, move |db, g, _| {
        Ok(bookmarks::for_book(db, &g.id, &book)?)
    })
    .await?;
    Ok(ok(&json!({ "bookmarks": listed })))
}

/// A note, draft or bookmark goes on the book's edition, which Kotlin makes when there is none (M6): such a book
/// goes to Kotlin before anything is read or written for it.
async fn edition_exists(api: &Arc<Api>, book: &str) -> Result<(), Stop> {
    let b = book.to_owned();
    if api
        .db(move |store| store.read(|db| Ok(notes::has_edition(db, &b)?)))
        .await?
    {
        Ok(())
    } else {
        Err(Stop::Forward)
    }
}

/// `trustedMutation`, the library and a TV's cookie, then the body: all before the reply is private.
async fn write_request<T: serde::de::DeserializeOwned>(
    api: &Arc<Api>,
    call: &mut Call,
    display: bool,
    maximum: usize,
) -> Result<(Option<String>, T), Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let input = call.json(maximum).await?;
    Ok((token, input))
}

/// The reader's edition of `book` (`loadEditionSummaries`' choice); one gone since [`edition_exists`] looked is
/// Kotlin's to make again.
async fn edition(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<String, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    api.db(move |store| store.read(|db| Ok(notes::edition_for(db, &p, &b)?)))
        .await?
        .ok_or(Stop::Forward)
}

/// The note's place, checked against the edition's own text, with the server's chapter for it.
fn placed(db: &Connection, edition: &str, input: &notes::Input) -> wordperch_accounts::Result<notes::Input> {
    let known = notes::section_length(db, edition, &input.href)?;
    if known.is_none_or(|length| i64::from(input.end) > i64::try_from(length).unwrap_or(i64::MAX)) {
        return Err(Error::Failure("invalid_note"));
    }
    let mut input = input.clone();
    input.chapter = notes::chapter(db, edition, &input.href)?.or(input.chapter);
    Ok(input)
}

/// `POST /books/{id}/notes` and its TV twin: a highlight, with the reader's words if any.
async fn add_note(api: &Arc<Api>, call: &mut Call, display: bool, book: String) -> Result<Response, Stop> {
    edition_exists(api, &book).await?;
    let (token, input): (_, notes::Input) = write_request(api, call, display, 16_000).await?;
    notes::validate(&input)?;
    let reader = reader(api, token, display).await?;
    if !display
        && let Some(expected) = call.parts.headers.get("X-WordPerch-Reader")
        && expected.as_bytes() != reader.grant.id.as_bytes()
    {
        return Err(refused("checkpoint_reader_changed"));
    }
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let note = in_book(api, &reader, true, move |db, g, now| {
        let input = placed(db, &edition, &input)?;
        notes::insert(db, &g.id, &book, &edition, &input, now)
    })
    .await?;
    Ok(created(&note))
}

/// `POST /display/books/{id}/note-drafts`: a note the TV heard, kept for the reader to finish on another device.
async fn add_draft(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    edition_exists(api, &book).await?;
    let (token, input): (_, notes::Input) = write_request(api, call, true, 16_000).await?;
    notes::validate(&input)?;
    if input.id.is_none() {
        return Err(refused("invalid_note"));
    }
    let reader = reader(api, token, true).await?;
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let device = reader.device.clone();
    let draft = in_book(api, &reader, true, move |db, g, now| {
        let name: Option<String> = match &device {
            Some(id) => rusqlite::OptionalExtension::optional(db.query_row(
                "SELECT name FROM display_device WHERE id=?",
                [id],
                |r| r.get(0),
            ))?,
            None => None,
        };
        let input = placed(db, &edition, &input)?;
        notes::save_draft(db, &g.id, &book, &edition, &input, name.as_deref(), now)
    })
    .await?;
    Ok(created(&draft))
}

/// `POST /books/{id}/bookmarks` and its TV twin: a place in the book's own text, or how far down a scanned page.
async fn add_bookmark(api: &Arc<Api>, call: &mut Call, display: bool, book: String) -> Result<Response, Stop> {
    edition_exists(api, &book).await?;
    let (token, input): (_, bookmarks::Input) = write_request(api, call, display, 4_000).await?;
    bookmarks::validate(&input)?;
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let mark = in_book(api, &reader, true, move |db, g, now| {
        let known = notes::section_length(db, &edition, &input.href)?;
        let limit = match known {
            Some(0) if bookmarks::scan_page(&input.href) => Some(bookmarks::SCAN_PAGE_DEPTH),
            known => known,
        };
        let offset = usize::try_from(input.offset).unwrap_or(0);
        if limit.is_none_or(|limit| offset > limit) {
            return Err(Error::Failure("invalid_bookmark"));
        }
        let chapter = notes::chapter(db, &edition, &input.href)?;
        bookmarks::insert(db, &g.id, &book, &edition, &input, chapter, now)
    })
    .await?;
    Ok(created(&mark))
}

/// `BookLoans`.
#[derive(Serialize)]
struct BookLoans {
    enabled: bool,
    borrowed: Option<Borrowed>,
    lent: Vec<Lent>,
    candidates: Vec<loans::Candidate>,
}

/// `LentLoan`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lent {
    id: String,
    borrower: String,
    due_at: i64,
}

/// `ServerSettings.lending`: on unless the owner turned it off.
fn lending_on(db: &Connection) -> rusqlite::Result<bool> {
    let value: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
        "SELECT value FROM server_setting WHERE name='lending'",
        [],
        |r| r.get(0),
    ))?;
    Ok(value.as_deref() != Some("false"))
}

/// `GET /books/{id}/loans`.
async fn book_loans(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    Ok(ok(&loans_of(api, &reader, book).await?))
}

/// `bookLoans`: the reader's loan of the book, or the loans they made of it and whom else they could lend it to.
/// Neither step checks the session again, as Kotlin's don't.
async fn loans_of(api: &Arc<Api>, reader: &Reader, book: String) -> Result<BookLoans, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.clone());
    let now = now();
    let borrowed = api
        .db(move |store| {
            store.write(|tx| {
                let Some(loan) = loans::open(tx, &p, &b, now)? else {
                    return Ok(None);
                };
                let borrowed = Borrowed {
                    lender: loans::reader_name(tx, &loan.lender)?,
                    id: loan.id,
                    due_at: loan.due_at,
                    can_renew: !loan.renewed,
                };
                Ok(Some((borrowed, lending_on(tx)?)))
            })
        })
        .await?;
    if let Some((borrowed, enabled)) = borrowed {
        return Ok(BookLoans {
            enabled,
            borrowed: Some(borrowed),
            lent: Vec::new(),
            candidates: Vec::new(),
        });
    }
    if !opens_own(api, reader, &book).await? {
        return Err(refused("book_not_found"));
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let mine = loans::lent(tx, &p, &book, now)?;
                let enabled = lending_on(tx)?;
                let mut except: Vec<&str> = mine.iter().map(|l| l.borrower.as_str()).collect();
                except.push(&p);
                let candidates = if enabled {
                    loans::household(tx, &c, &except)?
                } else {
                    Vec::new()
                };
                let mut lent = Vec::with_capacity(mine.len());
                for loan in &mine {
                    lent.push(Lent {
                        id: loan.id.clone(),
                        borrower: loans::reader_name(tx, &loan.borrower)?,
                        due_at: loan.due_at,
                    });
                }
                Ok(BookLoans {
                    enabled,
                    borrowed: None,
                    lent,
                    candidates,
                })
            })
        })
        .await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LendInput {
    borrower: String,
}

/// `POST /books/{id}/loans`: the lender opens the book through their own access; the borrower is a reader here who
/// can't, and the book is within their age limit.
async fn lend(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, LendInput) = write_request(api, call, false, 1_000).await?;
    let borrower = input.borrower;
    early(id_in(&borrower, 1..=64, "invalid_loan"))?;
    if !api.db(|store| store.read(|db| Ok(lending_on(db)?))).await? {
        return Err(refused("lending_off"));
    }
    let lender = reader(api, token.clone(), false).await?;
    if borrower == lender.grant.id {
        return Err(refused("invalid_loan"));
    }
    if !opens_own(api, &lender, &book).await? {
        return Err(refused("book_not_found"));
    }
    let target = match scheduled(api, &borrower).await {
        Err(Stop::Fail(Error::Failure(_))) => return Err(refused("invalid_loan")),
        other => other?,
    };
    if opens_own(api, &target, &book).await? {
        return Err(refused("borrower_has_book"));
    }
    let Upstream { age, .. } = with_upstream(api, &target).await?;
    let (c, b) = (lender.connection.clone(), book.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(query::book(db, &c, &b)?)))
        .await?;
    // `Catalog.allows` with the book's own library: only the age limit counts.
    let allowed = |l: &query::Book| match age.filter(|a| a.rating > 0) {
        None => true,
        Some(age) if l.age_rating <= 0 => age.include_unrated,
        Some(age) => l.age_rating <= i64::from(age.rating),
    };
    if listed.as_ref().is_some_and(|l| !allowed(l)) {
        return Err(refused("loan_age_limit"));
    }
    let b = book.clone();
    in_book(api, &lender, true, move |db, g, now| {
        let offset = loans::server_offset(db, now + loans::SECONDS)?;
        loans::lend(db, &b, &g.id, &borrower, now, offset)
    })
    .await?;
    let again = super::catalog::reader(api, token, false).await?;
    Ok(created(&loans_of(api, &again, book).await?))
}

/// `PUT /me/books/{id}/marks` and its TV twin. A reader's own device checks their access to the book first.
async fn mark(api: &Arc<Api>, call: &mut Call, display: bool, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    let change: marks::Change = call.json(1_000).await?;
    let token = token(api, &call.parts, display).await?;
    if !display {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &book).await?;
    }
    let marked = act(api, token, display, true, move |db, g, now| {
        marks::mark(db, &g.id, &book, &change, now)
    })
    .await?;
    Ok(ok(&marked))
}

/// `POST /me/books/{id}/start-over` and its TV twin: never private.
async fn start_over(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&book, 1..=64, "book_not_found")?;
    let token = token(api, parts, display).await?;
    if !display {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &book).await?;
    }
    act(api, token, display, true, move |db, g, _| {
        Ok(marks::start_over(db, &g.id, &book)?)
    })
    .await?;
    Ok(no_content())
}

/// `POST /me/stats/finishes`: a finish to add needs the book open to the reader; moving or removing one doesn't.
async fn change_finish(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: stats::FinishChange = call.json(1_000).await?;
    let token = token(api, &call.parts, false).await?;
    if !change.valid() {
        return Err(refused("invalid_finish"));
    }
    if change.at.is_none() {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &change.book_id).await?;
    }
    let finishes = act(api, token, false, true, move |db, g, now| {
        stats::change_finish(db, &g.id, &change, now)
    })
    .await?;
    Ok(ok(&json!({ "finishes": finishes })))
}

/// `POST /me/feedback` and its TV twin, under the reader's name now. Feedback about a book needs the book open to
/// the reader, or for a TV, only the TV still paired.
async fn send_feedback(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: feedback::Input = call.json(16_000).await?;
    let token = token(api, &call.parts, display).await?;
    if let Some(book) = &input.book_id {
        let reader = reader(api, token.clone(), display).await?;
        if !display {
            with_book(api, &reader, book).await?;
        }
    }
    let item = act(api, token, display, true, move |db, g, now| {
        feedback::send(db, &g.id, &g.name, &input, now)
    })
    .await?;
    Ok(created(&item))
}

/// `ReadingListAdd`: a list's ID as Kotlin's `ProviderId` reads it (a string, or a number as written), or a title.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ListAdd {
    #[serde(default)]
    list_id: Option<serde_json::Value>,
    #[serde(default)]
    title: Option<String>,
}

/// A `ProviderId`'s content; a number Rust might write differently from how it was sent goes to Kotlin.
fn provider_content(value: serde_json::Value) -> Result<Option<String>, Stop> {
    Ok(match value {
        serde_json::Value::Null => None,
        serde_json::Value::String(s) => Some(s),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Number(n) if n.is_u64() => Some(n.to_string()),
        _ => return Err(Stop::Forward),
    })
}

/// Kavita refused: `withUpstream`'s own handling, a rejected key unlinking the reader.
async fn kavita<T>(api: &Arc<Api>, reader: &Reader, answer: Result<T, wordperch_kavita::Failure>) -> Result<T, Stop> {
    match answer {
        Ok(value) => Ok(value),
        Err(failure) => Err(library_failed(api, reader, failure.0).await),
    }
}

/// `POST /me/books/{id}/lists`: onto a list of the reader's, or a new one, unless it holds the book already; then
/// the reader's lists as `GET /me/lists?book=` gives them.
async fn add_to_list(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    let input: ListAdd = call.json(1_000).await?;
    let list_id = input.list_id.map(provider_content).transpose()?.flatten();
    let token = token(api, &call.parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    let title = input
        .title
        .as_deref()
        .map(kotlin::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let bad_title = title
        .as_deref()
        .is_some_and(|t| kotlin::utf16_len(t) > 120 || t.chars().any(kotlin::is_iso_control));
    if list_id.is_none() == title.is_none() || bad_title {
        return Err(refused("invalid_list"));
    }
    with_book(api, &reader, &book).await?;
    let (series, chapter) = upstream_of(api, &reader, book.clone()).await?;
    let upstream = with_upstream(api, &reader).await?;
    let (k, key) = (&upstream.kavita, &upstream.key);
    let list = match (list_id, title) {
        (Some(id), _) => id,
        (None, title) => {
            let made = k.create_reading_list(key, &title.unwrap_or_default()).await;
            kavita(api, &reader, made).await?.id.to_string()
        }
    };
    let items = kavita(api, &reader, k.reading_list_items(key, &list).await).await?;
    if !items.iter().any(|i| is_book(i, &series, &chapter)) {
        let whole = chapter == WHOLE_SERIES;
        let added = k
            .add_to_reading_list(key, &list, &series, (!whole).then_some(chapter.as_str()))
            .await;
        kavita(api, &reader, added).await?;
    }
    let again = super::catalog::reader(api, token, false).await?;
    summaries(api, &again, Some(book)).await
}

/// `DELETE /me/books/{id}/lists/{list}`: every entry of the book on the list goes; then the reader's lists.
async fn remove_from_list(api: &Arc<Api>, parts: &Parts, book: String, list: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    if !super::browse::provider_id(&list) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure("list_not_found"))));
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    let (series, chapter) = upstream_of(api, &reader, book.clone()).await?;
    let upstream = with_upstream(api, &reader).await?;
    let (k, key) = (&upstream.kavita, &upstream.key);
    let items = kavita(api, &reader, k.reading_list_items(key, &list).await).await?;
    for item in items.iter().filter(|i| is_book(i, &series, &chapter)) {
        let removed = k.remove_from_reading_list(key, &list, &item.id.to_string()).await;
        kavita(api, &reader, removed).await?;
    }
    let again = super::catalog::reader(api, token, false).await?;
    summaries(api, &again, Some(book)).await
}
