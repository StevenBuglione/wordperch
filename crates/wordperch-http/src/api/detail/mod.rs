//! A book's own routes, for the reader and a paired TV (M10 S5c; Kotlin `content/CatalogRoutes.kt`,
//! `display/DisplayRoutes.kt`, `assistant/AssistantRoutes.kt`): the book as a shelf lists it, its page, the issue
//! after it, a TV opening it, and counting everything before the reader's place as read.
//!
//! A book is prepared here when its page or a TV needs it ([`prepare::prepare`]), not through Kotlin's
//! `/internal/prepare`. A book another reader lent this one goes to Kotlin before anything is written for it: its
//! access is the lender's (S4). Every route refuses in Kotlin's order, with the private headers as Kotlin sends them.

mod next;
mod open;
mod page;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_accounts::Error;
use wordperch_library::catalog::{query, states};
use wordperch_reading::evidence;

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::{lent, own_open, with_book};
use super::catalog::{Reader, current, reader};
use super::edition::permitted;
use super::prepare;

pub(in crate::api) use page::book_detail;

/// One route, by method and path. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Shelf(String),
    Detail { display: bool, book: String },
    NextIssue { display: bool, book: String },
    Open(String),
    ReadToPlace { display: bool, book: String },
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let rest = rest.strip_prefix("books/")?;
    let Some((book, action)) = rest.split_once('/') else {
        return if method == Method::GET && !display {
            super::segment(rest).map(Route::Shelf)
        } else {
            None
        };
    };
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::GET, "detail") => Route::Detail { display, book },
        (&Method::GET, "next-issue") => Route::NextIssue { display, book },
        (&Method::POST, "open") if display => Route::Open(book),
        (&Method::POST, "read-to-place") => Route::ReadToPlace { display, book },
        _ => return None,
    })
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let p = &call.parts;
    let result = match route {
        Route::Shelf(book) => shelf(api, p, book).await,
        Route::Detail { display, book } => detail(api, p, display, book).await,
        Route::NextIssue { display, book } => next_issue(api, p, display, book).await,
        Route::Open(book) => open_book(api, p, book).await,
        Route::ReadToPlace { display, book } => read_to_place(api, p, display, book).await,
    };
    finish(call, Private::Before, result)
}

/// The library must be served and a TV's cookie well formed before the reply is private, then `grant(token)` or
/// `displayGrant(token)`.
async fn signed_in(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = early(token(api, parts, display).await)?;
    reader(api, token, display).await
}

/// A book as a shelf lists it (`ShelfBook`): no series, number or year here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shelf {
    id: String,
    title: String,
    library: String,
    author: Option<String>,
    progress_percent: i32,
    series: Option<String>,
    series_id: Option<String>,
    number: Option<f64>,
    year: Option<i32>,
    status: &'static str,
}

/// `GET /books/{id}` (`detail`): the book's title in its library, its author and where the reader is in it.
async fn shelf(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    let own = own_open(api, &reader, &book).await?;
    current(api, &reader).await?;
    let (p, c, b) = (reader.grant.id.clone(), reader.connection.clone(), book.clone());
    let (author, state) = api
        .db(move |store| {
            store.read(|db| {
                let author = query::book(db, &c, &b)?.and_then(|l| l.author().map(str::to_owned));
                Ok((author, states::reading_states(db, &p, &c)?.remove(&b)))
            })
        })
        .await?;
    Ok(ok(&Shelf {
        library: own.label(),
        id: book,
        title: own.title,
        author,
        progress_percent: state.as_ref().map_or(0, |s| s.percent),
        series: None,
        series_id: None,
        number: None,
        year: None,
        status: state.map_or("unread", |s| s.status),
    }))
}

/// `GET /books/{id}/detail` and the TV's `GET /display/books/{id}/detail` (`readerBookDetail`, `displayBookDetail`).
async fn detail(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    Ok(ok(&book_detail(api, &reader, &book, display).await?))
}

/// `GET /books/{id}/next-issue` and its TV twin.
async fn next_issue(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    Ok(ok(&next::next_issue(api, &reader, &book).await?))
}

/// `POST /display/books/{id}/open`: an Origin, the library and the TV's cookie, then the book opened.
async fn open_book(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, parts, true).await?;
    let (p, b) = (reader.grant.id.clone(), book.clone());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    Ok(ok(&open::open(api, &reader, &book).await?))
}

/// `POST /books/{id}/read-to-place` and its TV twin (`countReadToPlace`): Intelligence's permission, an Origin, the
/// library (and a TV's cookie), then everything before the reader's saved place counts as read.
async fn read_to_place(api: &Arc<Api>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    permitted(api, parts, |p| p.intelligence).await?;
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let (p, b) = (reader.grant.id.clone(), book.clone());
    let edition = api
        .db(move |store| store.read(|db| Ok(states::summaries(db, &p, std::slice::from_ref(&b))?.remove(&b))))
        .await?
        .ok_or(Stop::Fail(Error::Failure("reading_place_required")))?
        .edition;
    let reach = api
        .db(move |store| {
            store.write(|tx| {
                if !prepare::still(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                evidence::count_read_to_place(tx, &reader.grant.id, &edition)
            })
        })
        .await?;
    Ok(ok(
        &json!({ "href": reach.href, "offset": reach.offset, "done": reach.done }),
    ))
}
