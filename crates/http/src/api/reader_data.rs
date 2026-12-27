use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_audiobooks_api::{Asked, Audiobooks as _};
use wordperch_helpers_api::{Archived, Helpers as _};
use wordperch_intelligence_api::assistant::history::HistoryCalls as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_notebook_api::Notebook as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::forget::Forget as _;
use wordperch_reading_api::restore::Restore as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_core::utf16;
use wordperch_reading_api::recorded::Recording;
use wordperch_reading_api::restore::{Here, Incoming, Report, Unpacked};
use wordperch_signals::hub::Forget;
use wordperch_store::{Connection, Error, Transaction};

use super::Api;
use super::account::{
    Call, DRAIN, Private, Stop, act, drain, finish, id_in, no_content, ok, personal, token, trusted, untrusted, upload,
};
use super::book::with_book;
use super::catalog::{Reader, reader};
use super::support::{Cookie, failure};
use crate::{Ports, Services};

const MAX_UPLOAD: usize = 32 << 20;

#[derive(Debug, Clone)]
pub(super) enum Route {
    DeleteProfile,
    ForgetBook(String),
    Import,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::DELETE, "me") => Some(Route::DeleteProfile),
        (&Method::POST, "me/import") => Some(Route::Import),
        (&Method::DELETE, book) => super::segment(book.strip_prefix("me/books/")?).map(Route::ForgetBook),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::DeleteProfile => (Private::After, delete_profile(api, &call.parts).await),
        Route::ForgetBook(book) => (Private::After, forget_book(api, &call.parts, book).await),
        Route::Import => (Private::Before, import(api, &mut call).await),
    };
    Ok(finish(private, result))
}

async fn forget_study<S: Services>(api: &Arc<Api<S>>, reader: &str, book: Option<&str>) -> Result<(), Stop> {
    let removed = api.study.forget(reader, book);
    let reader = reader.to_owned();
    api.db(move |store| store.write(|db| S::AiHistory::forget_operations(db, &reader, &removed)))
        .await?;
    Ok(())
}

pub(in crate::api) fn forgotten<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    now: i64,
) -> wordperch_store::Result<Vec<(String, i64)>> {
    let mut pages = S::Notebook::forget_tidied::<Ports<S>>(db, reader, book, now * 1_000)?;
    pages.extend(S::Notebook::forget_diary::<Ports<S>>(db, reader, book, now * 1_000)?);
    let recorded = S::LibraryRecordings::audiobooks_of(db, book)?;
    S::Audiobooks::forget(db, reader, &recorded)?;
    S::ReadingForget::forget_book(db, reader, book)?;
    Ok(pages)
}

async fn forget_book<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&book, 1..=64, "book_not_found")?;
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    with_book(api, &reader, &book).await?;
    forget_study(api, &reader.grant.id, Some(&book)).await?;
    let named = book.clone();
    let forgotten = act(api, token, false, true, move |db, grant, now| {
        forgotten::<S>(db, &grant.id, &book, now)
    })
    .await?;
    api.pages_changed(&reader.grant.id, None, forgotten);
    api.forget_records_of_book(&reader.grant.id, named).await;
    Ok(no_content())
}

async fn delete_profile<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = personal(api, parts, false, false, |db, grant, _| {
        S::AccountsAdminTrust::may_leave(db, &grant.id)?;
        Ok(grant.id.clone())
    })
    .await?;
    forget_study(api, &reader, None).await?;
    personal(api, parts, false, true, |db, grant, _| {
        S::AccountsAdminTrust::may_leave(db, &grant.id)?;
        let books = super::adding::forget::<S>(db, &grant.id, wordperch_store::now())?;
        S::ReadingForget::delete_profile(db, &grant.id)?;
        for book in &books {
            S::ReadingForget::forget_text(db, book)?;
        }
        Ok(())
    })
    .await?;
    api.folders.clear();
    super::adding::tidy(api).await;
    api.forget_records(Forget::Reader(reader)).await;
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

async fn import<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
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
        .and_then(utf16::to_long);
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
    let archive = match S::ReadingRestore::unpack(&bytes) {
        Unpacked::Text(text) => S::ReadingRestore::parse(&text)?,
        Unpacked::Missing => return Err(Stop::Fail(Error::Failure("invalid_archive"))),
        Unpacked::Thrown(Some(message)) => return Err(Stop::Fail(Error::Unhandled(message))),
        Unpacked::Thrown(None) => {
            let mut reply = StatusCode::INTERNAL_SERVER_ERROR.into_response();
            super::support::private(reply.headers_mut());
            return Err(Stop::Reply(reply));
        }
    };
    let visible = visible(api, &reader, &archive.books()).await?;
    let editions = editions(api, &reader, &archive, &visible).await?;
    let now = wordperch_store::now();
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    let listener = reader.clone();
    let report = api
        .db(move |store| {
            store.write(|tx| {
                if !S::AccountsReader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let here = Here {
                    visible: &visible,
                    editions: &editions,
                };
                let mut report = S::ReadingRestore::restore(tx, &g.id, &archive, &here, now)?;
                if let Some(notebook) = &archive.notebook {
                    let restored = S::Notebook::restore(tx, &g.id, notebook)?;
                    report.pages = restored.added;
                    report.already_here += restored.already_here;
                }
                report.helpers = helpers_back::<S>(tx, &g.id, &archive, now)?;
                put_back_recordings::<S>(tx, &listener, &archive.recordings, &mut report)?;
                Ok(report)
            })
        })
        .await?;
    Ok(ok(&report))
}

fn helpers_back<S: Services>(
    db: &Connection,
    reader: &str,
    archive: &Incoming,
    now: i64,
) -> wordperch_store::Result<i32> {
    let Some(helpers) = &archive.helpers else {
        return Ok(0);
    };
    let helpers: Vec<Archived> =
        serde_json::from_value(helpers.clone()).map_err(|_| Error::Failure("invalid_archive"))?;
    let restored = S::Helpers::restore(db, reader, &helpers, now)?;
    Ok(i32::try_from(restored).unwrap_or(i32::MAX))
}

fn put_back_recordings<S: Services>(
    tx: &Transaction<'_>,
    reader: &Reader,
    recordings: &[Recording],
    report: &mut Report,
) -> wordperch_store::Result<()> {
    if recordings.is_empty() {
        return Ok(());
    }
    let libraries = super::audiobooks::libraries::<S>(tx, reader)?;
    let asked = Asked {
        reader: &reader.grant.id,
        libraries: &libraries,
    };
    let restored = S::Audiobooks::restore(tx, asked, recordings, wordperch_store::now())?;
    report.places += restored.places;
    report.music += restored.music;
    report.already_here += restored.already_here;
    for title in restored.missing {
        if !report.missing_books.contains(&title) {
            report.missing_books.push(title);
        }
    }
    Ok(())
}

async fn visible<S: Services>(api: &Arc<Api<S>>, reader: &Reader, books: &[String]) -> Result<HashSet<String>, Stop> {
    let mut visible = HashSet::new();
    for book in books {
        if with_book(api, reader, book).await.is_ok() {
            visible.insert(book.clone());
        }
    }
    Ok(visible)
}

fn known_edition<S: Services>(
    db: &Connection,
    principal: &str,
    book: &str,
) -> wordperch_store::Result<Option<(String, String)>> {
    let Some(edition) = S::LibraryNotes::edition_for(db, principal, book)? else {
        return Ok(None);
    };
    let sha = S::ReadingEdition::source(db, &edition)?.map(|(sha, _)| sha);
    Ok(sha.map(|sha| (edition, sha)))
}

async fn editions<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    archive: &Incoming,
    visible: &HashSet<String>,
) -> Result<HashMap<String, (String, String)>, Stop> {
    let mut editions = HashMap::new();
    for book in archive.with_places().into_iter().filter(|b| visible.contains(b)) {
        let (p, b) = (reader.grant.id.clone(), book.clone());
        let known = api
            .db(move |store| store.read(|db| known_edition::<S>(db, &p, &b)))
            .await?;
        let edition = match known {
            Some(found) => Some(found),
            None => match super::prepare::prepare(api, reader, &book, super::prepare::Purpose::Background).await {
                Ok(copy) => Some((copy.edition_id, copy.source_sha256)),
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
