//! The reader's no-model Intelligence (M8 slice 1, Kotlin `assistant/AssistantRoutes.kt`, the TV's twins in
//! `DisplayRoutes.kt`, `StudyOperationRoutes.kt`'s recap scopes and `AccountRoutes.kt`'s ask history): X-Ray's index
//! and the chapter debrief, a book's recap scopes, the search of saved study notes, the assistant's rule-based turns
//! and clearing what the reader asked. None of them runs a model.
//!
//! While a local model is configured, Kotlin keeps every Intelligence route, these included. Where Kotlin answers with
//! an exception of its own, so does Rust (`Error::Unhandled`), except notes search that SQLite refuses (#272, slice
//! S5i), which goes to Kotlin ([`wordperch_intelligence::assistant::KOTLIN_ANSWERS`]).
//! Clearing the ask history drops the reader's study memory first, Rust's and (asked) Kotlin's, as its own clearing does.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::json;
use wordperch_accounts::reader as accounts;
use wordperch_accounts::{Error, now};
use wordperch_domain::intelligence::{debrief, scope::Scope, xray};
use wordperch_domain::kotlin;
use wordperch_intelligence::assistant::{self as intelligence, KOTLIN_ANSWERS, TurnRequest};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, no_content, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition, with_book};
use super::catalog::{Reader, reader};
use super::edition::permitted;
use super::reading::param;

/// One route, by method and path; `display` for a paired TV's twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Xray { book: String, display: bool },
    Debrief { book: String, display: bool },
    Recap { book: String, display: bool },
    SearchNotes,
    Turn,
    ClearHistory,
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "notes/search") => return Some(Route::SearchNotes),
        (&Method::POST, "assistant/turns") => return Some(Route::Turn),
        (&Method::DELETE, "me/ask-history") => return Some(Route::ClearHistory),
        (&Method::GET, _) => {}
        _ => return None,
    }
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match action {
        "xray" => Route::Xray { book, display },
        "debrief" => Route::Debrief { book, display },
        "recap-scopes" => Route::Recap { book, display },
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
    let (private, result) = match route {
        Route::Xray { book, display } => (Private::Before, xray_route(api, &call.parts, book, display).await),
        Route::Debrief { book, display } => (Private::Before, debrief_route(api, &call.parts, book, display).await),
        Route::Recap { book, display } => (Private::Before, recap_route(api, &call.parts, book, display).await),
        Route::SearchNotes => (Private::Before, search_route(api, &call.parts).await),
        Route::Turn => (Private::Before, turn_route(api, &mut call).await),
        Route::ClearHistory => (Private::After, clear_route(api, &call.parts).await),
    };
    finish(call, private, result.map_err(kotlin_answers))
}

/// Notes search SQLite refuses (#272) goes to Kotlin until slice S5i quotes the terms.
fn kotlin_answers(stop: Stop) -> Stop {
    match stop {
        Stop::Fail(Error::Failure(KOTLIN_ANSWERS)) => Stop::Forward,
        stop => stop,
    }
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// `toIntOrNull()` on a query parameter; digits of other scripts go to Kotlin.
fn int_param(parts: &Parts, name: &str) -> Result<Option<i32>, Stop> {
    let Some(value) = param(parts, name)? else {
        return Ok(None);
    };
    let number = kotlin::to_long(&value).map_err(|_| Stop::Forward)?;
    Ok(number.and_then(|n| i32::try_from(n).ok()))
}

/// The route's `active()` check, then a TV's cookie, both before the reply is private. A reader's cookie is read
/// only once it is.
async fn early_token(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Option<String>, Stop> {
    early(token(api, parts, display).await)
}

/// `block` on a read of the store, once the reader is still signed in the same way (`stillCurrent`).
async fn read_current<T: Send + 'static>(
    api: &Arc<Api>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !accounts::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(db, &g.id)
            })
        })
        .await?)
}

/// `readScope`: the book as the reader may open it, their edition of it (prepared now if they have none), and their
/// scope in it.
async fn read_scope(api: &Arc<Api>, token: Option<String>, display: bool, book: &str) -> Result<(Reader, Scope), Stop> {
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, book).await?;
    let edition = super::books::edition(api, &reader, book).await?;
    let b = book.to_owned();
    let scope = read_current(api, &reader, move |db, user| {
        intelligence::read_scope(db, user, &edition, &b)
    })
    .await?;
    Ok((reader, scope))
}

/// `GET /books/{id}/xray` and its TV twin: the people and places of the page, the chapter or the book so far, and
/// whether the reader's saved place is ahead of what they've read.
async fn xray_route(api: &Arc<Api>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let token = early_token(api, parts, display).await?;
    let which = param(parts, "scope")?.unwrap_or_else(|| "book".to_owned());
    let href = param(parts, "href")?;
    let (from, to) = (int_param(parts, "from")?, int_param(parts, "to")?);
    if href.as_deref().is_some_and(|h| kotlin::utf16_len(h) > 512) {
        return Err(refused("invalid_xray"));
    }
    let (reader, scope) = read_scope(api, token, display, &book).await?;
    let mut index = xray::xray_index(&scope, &which, href.as_deref(), from, to).map_err(|f| refused(f.0))?;
    let (p, b) = (reader.grant.id.clone(), book);
    index.behind = api
        .db(move |store| store.read(|db| intelligence::behind(db, &p, &b)))
        .await?;
    Ok(ok(&index))
}

/// `GET /books/{id}/debrief?chapter=` and its TV twin: the chapter's moments, as far as the reader has read.
async fn debrief_route(api: &Arc<Api>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let token = early_token(api, parts, display).await?;
    let chapter = early(int_param(parts, "chapter")?.ok_or(refused("invalid_xray")))?;
    if !(1..=2000).contains(&chapter) {
        return Err(refused("invalid_xray"));
    }
    let (_, scope) = read_scope(api, token, display, &book).await?;
    Ok(ok(&debrief::chapter_debrief(&scope, chapter)))
}

/// `GET /books/{id}/recap-scopes` and its TV twin: private from the start, then the reader's book and its scopes.
async fn recap_route(api: &Arc<Api>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, &book).await?;
    let scopes = read_current(api, &reader, move |db, user| intelligence::recap(db, user, &book)).await?;
    Ok(ok(&scopes))
}

/// `GET /notes/search?q=`: the reader's saved study notes that match, inside what they've read.
async fn search_route(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = early_token(api, parts, false).await?;
    let query = kotlin::trim(&param(parts, "q")?.unwrap_or_default()).to_owned();
    if kotlin::utf16_len(&query) > 200 {
        return early(Err(refused("invalid_assistant_turn")));
    }
    let reader = reader(api, token, false).await?;
    let hits = read_current(api, &reader, move |db, user| {
        intelligence::search_notes(db, user, &query)
    })
    .await?;
    Ok(ok(&hits))
}

/// `POST /assistant/turns`: the Intelligence permission, an Origin, the library, the body, then the turn in the
/// reader's edition when it names one, or on their account.
async fn turn_route(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early_token(api, &call.parts, false).await?;
    let request: TurnRequest = call.json(16_384).await?;
    let reader = reader(api, token, false).await?;
    let response = if let Some(edition) = request.edition_id.clone() {
        checked_edition(api, &reader, &edition, false).await?;
        in_edition(api, &reader, move |db, user, now| {
            intelligence::run_turn(db, user, &request, now)
        })
        .await?
    } else {
        let (g, c) = (reader.grant, reader.connection);
        api.db(move |store| {
            store.write(|tx| {
                let now = now();
                if !accounts::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                intelligence::run_turn(tx, &g.id, &request, now)
            })
        })
        .await?
    };
    Ok(ok(&response))
}

/// `DELETE /me/ask-history`: Kotlin drops the reader's study memory, then their finished model work, voice turns and
/// questions go.
async fn clear_route(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    api.upstream
        .invalidate(&json!({ "scopes": ["study"], "reader": reader.grant.id }))
        .await;
    let removed = api.study.forget(&reader.grant.id, None);
    act(api, token, false, true, move |db, grant, _| {
        intelligence::forget_operations(db, &grant.id, &removed)?;
        intelligence::clear_history(db, &grant.id)
    })
    .await?;
    Ok(no_content())
}
