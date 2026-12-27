mod held;
mod names;
mod next;
mod open;
mod page;

use std::sync::Arc;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::catalog::text::Text as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_reading_api::evidence::Evidence as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use wordperch_contract::types::BookOwnCover;
use wordperch_permissions_api::Permission;
use wordperch_store::Error;

use super::Api;
use super::access;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::adding::shared;
use super::book::{any_copy, hidden, with_book};
use super::browse::{ShelfBook, add_own_facts};
use super::catalog::{Reader, combined_with, reader};
use super::own_cover;
use super::prepare;
use super::support::language;
use crate::Services;

pub(in crate::api) use held::may_know_of_gone;
pub(in crate::api) use page::{SectionInfo, book_detail};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Shelf { display: bool, book: String },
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
        return (method == Method::GET)
            .then(|| super::segment(rest))
            .flatten()
            .map(|book| Route::Shelf { display, book });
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
        Route::Shelf { display, book } => shelf(api, p, display, book).await,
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
struct Told {
    #[serde(flatten)]
    book: ShelfBook,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    genres: Vec<String>,
}

async fn shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    let own = any_copy(api, &reader, &book).await?;
    let (p, c, b) = (
        reader.grant.id.clone(),
        own.upstream.source.connection.clone(),
        book.clone(),
    );
    let book = ShelfBook::named(book, own.title.clone(), own.label());
    let view = combined_with(api, &reader, Some(own.opened())).await?.view();
    let known = api
        .db(move |store| {
            store.read(|db| {
                let about = match page::listed_in::<S>(db, &view, &b)? {
                    Some(listed) => Some(listed),
                    None => S::LibraryCatalogQuery::book(db, &c, &b)?,
                };
                let state = S::LibraryCatalogStates::reading_state(db, &p, &b, view.limit())?;
                let mut known = book.known(about.as_ref(), state.as_ref());
                add_own_facts::<S>(db, &view, &p, std::slice::from_mut(&mut known))?;
                Ok(Told {
                    book: known,
                    genres: about
                        .as_ref()
                        .map_or_else(Vec::new, |book| S::LibraryCatalogText::genres(&book.genres)),
                    summary: about.and_then(|book| book.summary),
                })
            })
        })
        .await?;
    Ok(ok(&known))
}

#[derive(Serialize)]
struct Shown {
    #[serde(flatten)]
    detail: page::BookDetail,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    shared: bool,
    #[serde(rename = "ownCover", skip_serializing_if = "Option::is_none")]
    own_cover: Option<BookOwnCover>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    copies: Vec<held::BookCopy>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unavailable: bool,
}

async fn detail<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    let detail = match book_detail(api, &reader, &book, display).await {
        Err(Stop::Fail(Error::Failure("book_not_found"))) => {
            let gone = held::unavailable(api, &reader, &book, display).await?;
            let detail = gone.ok_or_else(hidden)?.said_in(language(parts));
            return Ok(ok(&Shown {
                detail,
                shared: false,
                own_cover: None,
                copies: Vec::new(),
                unavailable: true,
            }));
        }
        other => other?.said_in(language(parts)),
    };
    let own_cover = if display {
        None
    } else {
        Some(own_cover::of(api, parts, &reader.grant.id, &book, detail.place.clone()).await?)
    };
    let admin = !display && access::of(parts).is_ok_and(|who| who.may::<S>(Permission::OpenAdministration));
    let (principal, id) = (reader.grant.id.clone(), book.clone());
    let (shared, several) = api
        .db(move |store| {
            store.read(|db| {
                Ok((
                    admin && shared::is_shared::<S>(db, &id)?,
                    S::LibraryCopies::several(db, &id, &principal)?,
                ))
            })
        })
        .await?;
    let copies = if several {
        held::copies(api, &reader, &book).await?
    } else {
        Vec::new()
    };
    Ok(ok(&Shown {
        detail,
        shared,
        own_cover,
        copies,
        unavailable: false,
    }))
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
