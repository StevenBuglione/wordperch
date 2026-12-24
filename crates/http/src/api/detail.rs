mod names;
mod next;
mod open;
mod page;

use std::sync::Arc;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_reading_api::evidence::Evidence as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::{any_copy, with_book};
use super::catalog::{Reader, reader};
use super::prepare;
use crate::Services;

pub(in crate::api) use page::book_detail;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Shelf(String),
    Detail { display: bool, book: String },
    NextIssue { display: bool, book: String },
    Open(String),
    ReadToPlace { display: bool, book: String },
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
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
    Ok(finish(Private::Before, result))
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = early(token(api, parts, display).await)?;
    reader(api, token, display).await
}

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
    #[serde(skip_serializing_if = "Option::is_none")]
    started_in: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    estimate: bool,
}

async fn shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    let own = any_copy(api, &reader, &book).await?;
    let (p, c, b) = (
        reader.grant.id.clone(),
        own.upstream.source.connection.clone(),
        book.clone(),
    );
    let (author, state) = api
        .db(move |store| {
            store.read(|db| {
                let author = S::LibraryCatalogQuery::book(db, &c, &b)?.and_then(|l| l.author().map(str::to_owned));
                Ok((author, S::LibraryCatalogStates::reading_states(db, &p)?.remove(&b)))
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
        status: state.as_ref().map_or("unread", |s| s.status),
        estimate: state.as_ref().is_some_and(|s| s.estimate),
        started_in: state.and_then(|s| s.started_in),
    }))
}

async fn detail<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    Ok(ok(&book_detail(api, &reader, &book, display).await?))
}

async fn next_issue<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    Ok(ok(&next::next_issue(api, &reader, &book).await?))
}

async fn open_book<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, parts, true).await?;
    Ok(ok(&open::open(api, &reader, &book).await?))
}

async fn read_to_place<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let (p, b) = (reader.grant.id.clone(), book.clone());
    let edition = api
        .db(move |store| {
            store.read(|db| Ok(S::LibraryCatalogStates::summaries(db, &p, std::slice::from_ref(&b))?.remove(&b)))
        })
        .await?
        .ok_or(Stop::Fail(Error::Failure("reading_place_required")))?
        .edition;
    let reach = api
        .db(move |store| {
            store.write(|tx| {
                if !prepare::still::<S>(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                S::ReadingEvidence::count_read_to_place(tx, &reader.grant.id, &edition)
            })
        })
        .await?;
    Ok(ok(
        &json!({ "href": reach.href, "offset": reach.offset, "done": reach.done }),
    ))
}
