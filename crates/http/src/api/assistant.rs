use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::history::HistoryCalls as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::assistant::turns::TurnsCalls as _;
use wordperch_speech_api::Receipts as _;
use wordperch_study_api::search::Search as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts_api::reader::Grant;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::turns::{TurnRequest, TurnResponse};
use wordperch_intelligence_api::rules::chapter_people::chapter_people;
use wordperch_intelligence_api::rules::debrief::{self, Part};
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::rules::xray;
use wordperch_library_api::catalog::states::{CHAPTER_MIN_CHARS, States as _};

use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, act, early, finish, no_content, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition, with_book};
use super::catalog::{Reader, reader};
use super::key_limit;
use super::prepare::contents;
use super::reading::param;
use crate::Ports;
use crate::Services;
use crate::api::access::Token;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Xray { book: String, display: bool },
    ChapterPeople { book: String, display: bool },
    Debrief { book: String, display: bool },
    Recap { book: String, display: bool },
    SearchNotes,
    Turn,
    ClearHistory,
}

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
        "chapter-people" => Route::ChapterPeople { book, display },
        "debrief" => Route::Debrief { book, display },
        "recap-scopes" => Route::Recap { book, display },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Xray { book, display } => (Private::Before, xray_route(api, &call.parts, book, display).await),
        Route::ChapterPeople { book, display } => {
            (Private::Before, people_route(api, &call.parts, book, display).await)
        }
        Route::Debrief { book, display } => (Private::Before, debrief_route(api, &call.parts, book, display).await),
        Route::Recap { book, display } => (Private::Before, recap_route(api, &call.parts, book, display).await),
        Route::SearchNotes => (Private::Before, search_route(api, &call.parts).await),
        Route::Turn => (Private::Before, turn_route(api, &mut call).await),
        Route::ClearHistory => (Private::After, clear_route(api, &call.parts).await),
    };
    Ok(finish(private, result))
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

fn int_param(parts: &Parts, name: &str) -> Option<i32> {
    param(parts, name).and_then(|v| wordperch_core::java::number::to_int_or_null(&v))
}

async fn early_token<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Option<Token>, Stop> {
    early(token(api, parts, display).await)
}

async fn read_current<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(db, &g.id)
            })
        })
        .await?)
}

async fn read_scope<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    book: &str,
) -> Result<(Reader, Scope), Stop> {
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, book).await?;
    let edition = super::books::edition(api, &reader, book).await?;
    let b = book.to_owned();
    let scope = read_current(api, &reader, move |db, user| {
        S::AiScope::read_scope::<Ports<S>>(db, user, &edition, &b)
    })
    .await?;
    Ok((reader, scope))
}

async fn xray_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let token = early_token(api, parts, display).await?;
    let which = param(parts, "scope").unwrap_or_else(|| "book".to_owned());
    let href = param(parts, "href");
    let (from, to) = (int_param(parts, "from"), int_param(parts, "to"));
    if href.as_deref().is_some_and(|h| utf16::utf16_len(h) > 512) {
        return Err(refused("invalid_xray"));
    }
    let (reader, scope) = read_scope(api, token, display, &book).await?;
    let mut index = xray::xray_index(&scope, &which, href.as_deref(), from, to).map_err(|f| refused(f.0))?;
    let (p, b) = (reader.grant.id.clone(), book);
    index.behind = api
        .db(move |store| store.read(|db| S::AiScope::behind::<Ports<S>>(db, &p, &b)))
        .await?;
    Ok(ok(&index))
}

async fn people_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let token = early_token(api, parts, display).await?;
    let place = param(parts, "href").zip(int_param(parts, "at"));
    let place = place.filter(|(href, at)| utf16::utf16_len(href) <= 512 && *at >= 0);
    let (href, at) = early(place.ok_or(refused("invalid_xray")))?;
    let (reader, scope) = read_scope(api, token, display, &book).await?;
    let edition = super::books::edition(api, &reader, &book).await?;
    let contents = contents::of_edition(api, &edition).await;
    let people = api
        .db(move |_| {
            let numbers = Numbers::of(contents.as_deref());
            Ok::<_, Error>(chapter_people(&scope, &numbers, (&href, at)))
        })
        .await?;
    Ok(ok(&people))
}

async fn debrief_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let token = early_token(api, parts, display).await?;
    let chapter = early(int_param(parts, "chapter").ok_or(refused("invalid_xray")))?;
    if !(1..=2000).contains(&chapter) {
        return Err(refused("invalid_xray"));
    }
    let place = param(parts, "href").zip(int_param(parts, "at"));
    let (reader, scope) = read_scope(api, token, display, &book).await?;
    if place.is_none() && !scope.numbered {
        return Ok(ok(&debrief::chapter_debrief(&scope, chapter)));
    }
    let edition = super::books::edition(api, &reader, &book).await?;
    let printed = match place {
        Some((href, at)) => contents::chapter_around(api, &edition, &href, at).await,
        None => None,
    };
    let (number, parts) = match printed {
        Some((number, parts)) => (number.unwrap_or(chapter), parts),
        None => (chapter, files_of(api, edition, chapter).await?),
    };
    Ok(ok(&debrief::printed_debrief(&scope, number, &parts)))
}

async fn files_of<S: Services>(api: &Arc<Api<S>>, edition: String, chapter: i32) -> Result<Vec<Part>, Stop> {
    let sections = api
        .db(move |store| store.read(|db| Ok::<_, Error>(S::LibraryCatalogStates::section_words(db, &edition)?)))
        .await?;
    let counted = sections.into_iter().scan(0, |count, section| {
        *count += i32::from(section.length >= CHAPTER_MIN_CHARS);
        Some(((*count).max(1), section))
    });
    let inside = counted.filter(|(number, _)| *number == chapter);
    Ok(inside
        .map(|(_, section)| Part {
            href: section.href,
            start: 0,
            end: i32::MAX,
        })
        .collect())
}

async fn recap_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, &book).await?;
    let asked = book.clone();
    let mut scopes = read_current(api, &reader, move |db, user| {
        S::AiScope::recap::<Ports<S>>(db, user, &asked)
    })
    .await?;
    super::chapter_names::recap(api, &reader, &book, &mut scopes).await;
    Ok(ok(&scopes))
}

async fn search_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = early_token(api, parts, false).await?;
    let query = utf16::trim(&param(parts, "q").unwrap_or_default()).to_owned();
    if utf16::utf16_len(&query) > 200 {
        return early(Err(refused("invalid_assistant_turn")));
    }
    let reader = reader(api, token, false).await?;
    let limit = key_limit::of_request(api, parts).await?;
    let hits = read_current(api, &reader, move |db, user| {
        let kept = limit.kept::<S>(db, user)?;
        S::StudySearch::search_notes::<S::StudyReading>(db, user, &query, kept.editions())
    })
    .await?;
    Ok(ok(&hits))
}

async fn turn_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early_token(api, &call.parts, false).await?;
    let request: TurnRequest = call.json(16_384, "invalid_assistant_turn").await?;
    let reader = reader(api, token, false).await?;
    let response = if let Some(edition) = request.edition_id.clone() {
        checked_edition(api, &reader, &edition, false).await?;
        in_edition(api, &reader, move |db, user, now| {
            S::AiTurns::run_turn::<Ports<S>>(db, user, &request, now)
        })
        .await?
    } else {
        let (g, c) = (reader.grant, reader.connection);
        api.db(move |store| store.write(|tx| signed_in_turn::<S>(tx, &g, &c, &request)))
            .await?
    };
    Ok(ok(&response))
}

fn signed_in_turn<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    grant: &Grant,
    connection: &str,
    request: &TurnRequest,
) -> wordperch_store::Result<TurnResponse> {
    let now = now();
    if !S::AccountsReader::still_current(tx, grant, connection, now)? {
        return Err(Error::Failure("sign_in_required"));
    }
    S::AiTurns::run_turn::<Ports<S>>(tx, &grant.id, request, now)
}

async fn clear_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    let removed = api.study.forget(&reader.grant.id, None);
    act(api, token, false, true, move |db, grant, _| {
        S::AiHistory::forget_operations(db, &grant.id, &removed)?;
        S::AiHistory::clear_history(db, &grant.id)?;
        S::SpeechReceipts::clear(db, &grant.id)
    })
    .await?;
    Ok(no_content())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
