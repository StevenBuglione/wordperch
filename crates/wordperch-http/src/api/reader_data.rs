//! A reader's data taken away or put back (M10 S5e; Kotlin `library/AccountRoutes.kt`, `Library.forgetBook`,
//! `deleteProfile` and `importArchive`): `DELETE /me/books/{id}` forgets one book's private reading data,
//! `DELETE /me` deletes the reader's WordPerch profile and signs them out everywhere, and `POST /me/import` puts back
//! an export's `wordperch.json`.
//!
//! Both deletes end the study work kept in memory first, as Kotlin's `clearStudyMemory` and its call to the front
//! door's `/internal/forget-study` did: Kotlin's (hook `study`, while the child runs), then Rust's tickets and drafts
//! with the unfinished `ai_operation` rows of the tickets that ended. Then the rows go in one transaction, once the
//! reader is still signed in the same way. Nothing else of the reader's is held in memory: their AI tasks,
//! conversations, voice sessions and plugin instances write through rows Kotlin's deletes took away too, as before.
//!
//! An import reads the upload's text, asks the library which of the archive's books the reader may open, prepares the
//! ones with places that have no reading copy yet, and writes everything in one transaction. The upload is read as
//! Kotlin reads it (`restore::unpack` and `parse`): a ZIP Java's reader throws on gets Kotlin's 500 with the
//! exception's message, and JSON kotlinx refuses `invalid_archive`, before anything is written. A book another reader
//! lent this one counts as one they may open, as `withBook` has it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use wordperch_accounts::Error;
use wordperch_domain::kotlin;
use wordperch_reading::forget;
use wordperch_reading::restore::{self, Here, Incoming, Unpacked};

use super::Api;
use super::account::{
    Call, DRAIN, Private, Stop, act, drain, finish, id_in, no_content, ok, token, trusted, untrusted, upload,
};
use super::book::with_book;
use super::catalog::{Reader, reader};
use super::support::{Cookie, failure};

/// The largest upload an import reads (32 MiB).
const MAX_UPLOAD: usize = 32 << 20;

/// One route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    DeleteProfile,
    ForgetBook(String),
    Import,
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::DELETE, "me") => Some(Route::DeleteProfile),
        (&Method::POST, "me/import") => Some(Route::Import),
        (&Method::DELETE, book) => super::segment(book.strip_prefix("me/books/")?).map(Route::ForgetBook),
        _ => None,
    }
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::DeleteProfile => (Private::After, delete_profile(api, &call.parts).await),
        Route::ForgetBook(book) => (Private::After, forget_book(api, &call.parts, book).await),
        Route::Import => (Private::Before, import(api, &mut call).await),
    };
    finish(call, private, result)
}

/// Ends the reader's study work in memory, about `book` or all of it: Kotlin's (hook `study`), then Rust's tickets
/// and drafts, whose unfinished receipts go in a transaction of their own, as `/internal/forget-study` deletes them.
async fn forget_study(api: &Arc<Api>, reader: &str, book: Option<&str>) -> Result<(), Stop> {
    let mut scope = json!({ "scopes": ["study"], "reader": reader });
    if let Some(book) = book {
        scope["book"] = json!(book);
    }
    api.upstream.invalidate(&scope).await;
    let removed = api.study.forget(reader, book);
    let reader = reader.to_owned();
    api.db(move |store| store.write(|db| wordperch_intelligence::assistant::forget_operations(db, &reader, &removed)))
        .await?;
    Ok(())
}

/// `DELETE /me/books/{id}`: the reader's private data about a book they may open, and the jobs that could make it
/// again. Never private.
async fn forget_book(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&book, 1..=64, "book_not_found")?;
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    with_book(api, &reader, &book).await?;
    forget_study(api, &reader.grant.id, Some(&book)).await?;
    act(api, token, false, true, move |db, grant, _| {
        forget::forget_book(db, &grant.id, &book)
    })
    .await?;
    Ok(no_content())
}

/// `DELETE /me`: the reader's WordPerch profile goes and their cookie is cleared. Their Kavita account, its progress
/// and every book stay.
async fn delete_profile(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    forget_study(api, &reader.grant.id, None).await?;
    act(api, token, false, true, |db, grant, _| {
        forget::delete_profile(db, &grant.id)
    })
    .await?;
    let origin = parts
        .headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let clear = Cookie {
        name: "wordperch-reader",
        value: "",
        max_age: 0,
        expires_epoch: true,
        path: api.cookie_path(),
        secure: origin.starts_with("https:"),
        same_site: "Strict",
    };
    let mut reply = no_content();
    reply.headers_mut().insert(header::SET_COOKIE, clear.header());
    Ok(reply)
}

/// `POST /me/import`: the origin and the size are refused before the reply is private, the rest after.
async fn import(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let invalid = || Stop::Reply(failure(&Error::Failure("invalid_archive")));
    if !trusted(api, &call.parts) {
        drain(std::mem::take(&mut call.body), DRAIN).await;
        return Err(untrusted());
    }
    let length = call
        .parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(kotlin::to_long);
    if length.is_some_and(|n| n > 32 << 20) {
        drain(std::mem::take(&mut call.body), DRAIN).await;
        return Err(invalid());
    }
    let bytes = upload(std::mem::take(&mut call.body), MAX_UPLOAD)
        .await
        .ok_or_else(invalid)?;
    call.body = Body::from(bytes.clone());
    let token = token(api, &call.parts, false).await?;
    let reader = reader(api, token, false).await?;
    let archive = match restore::unpack(&bytes) {
        Unpacked::Text(text) => restore::parse(&text)?,
        Unpacked::Missing => return Err(Stop::Fail(Error::Failure("invalid_archive"))),
        Unpacked::Thrown(Some(message)) => return Err(Stop::Fail(Error::Unhandled(message))),
        Unpacked::Thrown(None) => {
            // An exception without a message: Ktor's 500 has no body at all.
            let mut reply = StatusCode::INTERNAL_SERVER_ERROR.into_response();
            super::support::private(reply.headers_mut());
            return Err(Stop::Reply(reply));
        }
    };
    let visible = visible(api, &reader, &archive.books()).await?;
    let editions = editions(api, &reader, &archive, &visible).await?;
    let now = wordperch_accounts::now();
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    let report = api
        .db(move |store| {
            store.write(|tx| {
                if !wordperch_accounts::reader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let here = Here {
                    visible: &visible,
                    editions: &editions,
                };
                restore::restore(tx, &g.id, &archive, &here, now)
            })
        })
        .await?;
    Ok(ok(&report))
}

/// The archive's books the reader may open here (`withBook`, any refusal leaving the book out). A book only Kotlin
/// can check sends the whole import to Kotlin.
async fn visible(api: &Arc<Api>, reader: &Reader, books: &[String]) -> Result<HashSet<String>, Stop> {
    let mut visible = HashSet::new();
    for book in books {
        match with_book(api, reader, book).await {
            Ok(()) => {
                visible.insert(book.clone());
            }
            Err(Stop::Forward) => return Err(Stop::Forward),
            Err(_) => {}
        }
    }
    Ok(visible)
}

/// For each visible book with places, its reading copy and that file's hash: the reader's edition
/// (`loadEditionSummaries`), else one prepared now; a book that can't be prepared has none.
async fn editions(
    api: &Arc<Api>,
    reader: &Reader,
    archive: &Incoming,
    visible: &HashSet<String>,
) -> Result<HashMap<String, (String, String)>, Stop> {
    let mut editions = HashMap::new();
    for book in archive.with_places().into_iter().filter(|b| visible.contains(b)) {
        let (p, b) = (reader.grant.id.clone(), book.clone());
        let known = api
            .db(move |store| {
                store.read(|db| {
                    let Some(edition) = wordperch_library::notes::edition_for(db, &p, &b)? else {
                        return Ok(None);
                    };
                    let sha: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
                        "SELECT source_sha256 FROM reading_edition WHERE id=?",
                        [&edition],
                        |r| r.get(0),
                    ))?;
                    Ok(sha.map(|sha| (edition, sha)))
                })
            })
            .await?;
        let edition = match known {
            Some(found) => Some(found),
            None => match super::prepare::prepare(api, reader, &book, true).await {
                Ok(copy) => Some((copy.edition_id, copy.source_sha256)),
                Err(Stop::Forward) => return Err(Stop::Forward),
                Err(_) => None,
            },
        };
        if let Some(edition) = edition {
            editions.insert(book, edition);
        }
    }
    Ok(editions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_take_one_book_segment() {
        assert!(matches!(route(&Method::DELETE, "me"), Some(Route::DeleteProfile)));
        assert!(matches!(route(&Method::POST, "me/import"), Some(Route::Import)));
        assert!(matches!(route(&Method::DELETE, "me/books/a%20b"), Some(Route::ForgetBook(b)) if b == "a b"));
        for (method, path) in [
            (Method::GET, "me/import"),
            (Method::DELETE, "me/books/"),
            (Method::DELETE, "me/books/a/lists/b"),
            (Method::POST, "me/books/a"),
            (Method::DELETE, "me/import"),
        ] {
            assert!(route(&method, path).is_none(), "{method} {path}");
        }
    }
}
