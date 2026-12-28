use std::sync::Arc;
use wordperch_accounts_api::reading_apps::ReadingApps as _;

use crate::Services;
use crate::opds::{ACQUISITION, EPUB, Feed, NAVIGATION, Navigation, SEARCH_TYPE, segment};
use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use wordperch_accounts_api::reading_apps::{Fetch, Login};
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Error, now};

use super::Api;
use super::access::person_may;
use super::account::{Call, Private, Stop, finish, library};
use super::catalog::{Reader, on_behalf};
use super::support::{language, private};
use super::{book, browse, prepare};

const MAX_QUERY: usize = 100;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Redirect,
    Root,
    Shelf { reading: bool },
    Series,
    SeriesBooks(String),
    Authors,
    AuthorBooks(String),
    OpenSearch,
    Search,
    Cover(String),
    File(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if method != Method::GET {
        return None;
    }
    let rest = local.strip_prefix("/opds")?;
    Some(match rest {
        "" => Route::Redirect,
        "/" => Route::Root,
        "/reading" => Route::Shelf { reading: true },
        "/recent" => Route::Shelf { reading: false },
        "/series" => Route::Series,
        "/authors" => Route::Authors,
        "/search.xml" => Route::OpenSearch,
        "/search" => Route::Search,
        _ => {
            if let Some(id) = rest.strip_prefix("/series/") {
                return Some(Route::SeriesBooks(super::segment(id)?));
            }
            if let Some(id) = rest.strip_prefix("/authors/") {
                return Some(Route::AuthorBooks(super::segment(id)?));
            }
            let (id, action) = rest.strip_prefix("/books/")?.split_once('/')?;
            match action {
                "cover" => Route::Cover(super::segment(id)?),
                "file" => Route::File(super::segment(id)?),
                _ => return None,
            }
        }
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    if matches!(route, Route::Redirect) {
        return Ok(redirect(api));
    }
    let result = answer(api, &call.parts, route).await;
    Ok(finish(Private::Before, result))
}

fn redirect<S: Services>(api: &Api<S>) -> Response {
    let mut reply = StatusCode::MOVED_PERMANENTLY.into_response();
    if let Ok(location) = HeaderValue::from_str(&format!("{}/opds/", api.base)) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    reply
}

async fn answer<S: Services>(api: &Arc<Api<S>>, parts: &Parts, route: Route) -> Result<Response, Stop> {
    library(api).await?;
    let cursor = param(parts, "cursor").filter(|c| utf16::utf16_len(c) <= browse::MAX_CURSOR);
    let access = authenticate(api, parts).await?;
    let principal = access.principal.as_str();
    may(api, principal, &route, language(parts)).await?;
    match route {
        Route::Redirect | Route::Root => Ok(root(api, language(parts))),
        Route::Shelf { reading } => shelf(api, principal, reading, cursor.as_deref(), language(parts)).await,
        Route::Series => series(api, principal, language(parts)).await,
        Route::SeriesBooks(id) => series_books(api, principal, id).await,
        Route::Authors => authors(api, principal, language(parts)).await,
        Route::AuthorBooks(id) => author_books(api, principal, id).await,
        Route::OpenSearch => Ok(reply(crate::opds::open_search(&api.base, language(parts)), SEARCH_TYPE)),
        Route::Search => search(api, principal, parts).await,
        Route::Cover(id) => cover(api, principal, &id).await,
        Route::File(id) => file(api, &access, &id).await,
    }
}

fn param(parts: &Parts, name: &str) -> Option<String> {
    super::support::query(&parts.uri, name)
}

struct Access {
    principal: String,
    password: String,
}

async fn authenticate<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Access, Stop> {
    let header = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    let Some((login, secret)) = crate::opds::basic(header) else {
        return Err(refused(language(parts)));
    };
    let access = api
        .db(move |store| store.write(|tx| access::<S>(tx, &login, &secret, now())))
        .await?;
    access.ok_or_else(|| refused(language(parts)))
}

async fn may<S: Services>(api: &Arc<Api<S>>, principal: &str, route: &Route, language: Language) -> Result<(), Stop> {
    let principal = principal.to_owned();
    let needed = if matches!(route, Route::File(_)) {
        Permission::Download
    } else {
        Permission::ReadLibrary
    };
    let allowed = api
        .db(move |store| store.read(|db| person_may::<S>(db, &principal, Through::ReadingApp, needed)))
        .await?;
    if allowed {
        Ok(())
    } else if needed == Permission::Download {
        Err(Stop::Fail(Error::Failure("download_denied")))
    } else {
        Err(refused(language))
    }
}

fn access<S: Services>(
    db: &Connection,
    login: &str,
    secret: &str,
    now: i64,
) -> wordperch_store::Result<Option<Access>> {
    let Some(Login {
        id,
        principal,
        verifier,
        last_used_at: last,
    }) = S::AccountsReadingApps::password(db, login, now)?
    else {
        let _ = wordperch_crypto::tokens::verifier_matches(secret, &[0; 32]);
        return Ok(None);
    };
    if !wordperch_crypto::tokens::verifier_matches(secret, &verifier) {
        return Ok(None);
    }
    if now - last.unwrap_or(0) >= 60 {
        S::AccountsReadingApps::used(db, &id, now)?;
    }
    Ok(Some(Access {
        principal,
        password: id,
    }))
}

async fn browsing<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reader, Stop> {
    on_behalf(api, principal, Through::ReadingApp, Permission::ReadLibrary).await
}

fn refused(language: Language) -> Stop {
    let mut reply = (StatusCode::UNAUTHORIZED, crate::opds::sign_in(language)).into_response();
    let headers = reply.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    private(headers);
    headers.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static(crate::opds::REALM));
    Stop::Reply(reply)
}

fn feed<S: Services>(api: &Api<S>, path: &str, id: &str, title: &str, kind: &str) -> Feed {
    Feed::new(&api.base, path, &format!("urn:wordperch:opds:{id}"), title, kind, now())
}

fn reply(body: String, kind: &str) -> Response {
    let mut reply = (StatusCode::OK, body).into_response();
    private(reply.headers_mut());
    if let Ok(value) = HeaderValue::from_str(&crate::opds::content_type(kind)) {
        reply.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    reply
}

fn render(feed: &Feed) -> Response {
    reply(feed.render(), &feed.kind)
}

fn root<S: Services>(api: &Api<S>, language: Language) -> Response {
    let mut out = feed(api, "", "root", "WordPerch", NAVIGATION);
    let entries = [
        (
            "reading",
            language.pick("Continue reading", "Seguir leyendo"),
            language.pick("Books you're reading", "Los libros que estás leyendo"),
            ACQUISITION,
            "subsection",
        ),
        (
            "recent",
            language.pick("Recently added", "Añadidos hace poco"),
            language.pick(
                "The newest books in your libraries",
                "Los libros más nuevos de tus bibliotecas",
            ),
            ACQUISITION,
            "http://opds-spec.org/sort/new",
        ),
        (
            "series",
            "Series",
            language.pick("Every series you can read", "Todas las series que puedes leer"),
            NAVIGATION,
            "subsection",
        ),
        (
            "authors",
            language.pick("Authors", "Autores"),
            language.pick("Every writer in your libraries", "Todos los autores de tus bibliotecas"),
            NAVIGATION,
            "subsection",
        ),
    ];
    for (target, title, about, kind, rel) in entries {
        out.navigation(Navigation {
            id: format!("urn:wordperch:opds:{target}"),
            title: title.into(),
            about: about.into(),
            target: target.into(),
            kind: kind.into(),
            rel: rel.into(),
            cover: None,
        });
    }
    render(&out)
}

async fn shelf<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    reading: bool,
    cursor: Option<&str>,
    language: Language,
) -> Result<Response, Stop> {
    let reader = browsing(api, principal).await?;
    let (path, title, status) = if reading {
        (
            "reading",
            language.pick("Continue reading", "Seguir leyendo"),
            "reading",
        )
    } else {
        ("recent", language.pick("Recently added", "Añadidos hace poco"), "all")
    };
    let (books, next) = browse::app_shelf(api, &reader, status, cursor).await?;
    let mut out = feed(api, path, path, title, ACQUISITION);
    out.link("up", out.href(""), Some(NAVIGATION));
    if let Some(next) = next {
        let href = out.href(&format!("{path}?cursor={}", segment(&next)));
        out.link("next", href, Some(ACQUISITION));
    }
    for book in books.iter().filter(|book| book.has_text()) {
        out.book(book.opds());
    }
    Ok(render(&out))
}

fn counted(n: i64, (one, many): (&str, &str)) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

async fn series<S: Services>(api: &Arc<Api<S>>, principal: &str, language: Language) -> Result<Response, Stop> {
    let reader = browsing(api, principal).await?;
    let all = browse::series_list(api, &reader, None).await?;
    let mut out = feed(api, "series", "series", "Series", NAVIGATION);
    out.link("up", out.href(""), Some(NAVIGATION));
    for s in all {
        let about: Vec<String> = [
            s.books
                .map(|n| counted(n, language.pick(("book", "books"), ("libro", "libros")))),
            s.author,
        ]
        .into_iter()
        .flatten()
        .collect();
        let id = segment(&s.id);
        out.navigation(Navigation {
            id: format!("urn:wordperch:series:{id}"),
            title: s.name,
            about: about.join(" · "),
            target: format!("series/{id}"),
            kind: ACQUISITION.into(),
            rel: "subsection".into(),
            cover: s.cover,
        });
    }
    Ok(render(&out))
}

async fn authors<S: Services>(api: &Arc<Api<S>>, principal: &str, language: Language) -> Result<Response, Stop> {
    let reader = browsing(api, principal).await?;
    let all = browse::author_list(api, &reader, None).await?;
    let mut out = feed(
        api,
        "authors",
        "authors",
        language.pick("Authors", "Autores"),
        NAVIGATION,
    );
    out.link("up", out.href(""), Some(NAVIGATION));
    for a in all {
        let series = a.series.filter(|n| *n > 0).map(|n| counted(n, ("series", "series")));
        let about: Vec<String> = [
            a.books
                .map(|n| counted(n, language.pick(("book", "books"), ("libro", "libros")))),
            series,
        ]
        .into_iter()
        .flatten()
        .collect();
        let id = segment(&a.id);
        out.navigation(Navigation {
            id: format!("urn:wordperch:author:{id}"),
            title: a.name,
            about: about.join(" · "),
            target: format!("authors/{id}"),
            kind: ACQUISITION.into(),
            rel: "subsection".into(),
            cover: a.cover,
        });
    }
    Ok(render(&out))
}

fn provider_id(id: &str, missing: &'static str) -> Result<(), Stop> {
    if browse::provider_id(id) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure(missing)))
    }
}

async fn series_books<S: Services>(api: &Arc<Api<S>>, principal: &str, id: String) -> Result<Response, Stop> {
    provider_id(&id, "series_not_found")?;
    let reader = browsing(api, principal).await?;
    let detail = browse::app_series(api, &reader, id.clone()).await?;
    let id = segment(&id);
    let mut out = feed(
        api,
        &format!("series/{id}"),
        &format!("series:{id}"),
        &detail.name,
        ACQUISITION,
    );
    out.link("up", out.href("series"), Some(NAVIGATION));
    for book in detail.books.iter().filter(|book| book.has_text()) {
        out.book(book.opds());
    }
    Ok(render(&out))
}

async fn author_books<S: Services>(api: &Arc<Api<S>>, principal: &str, id: String) -> Result<Response, Stop> {
    provider_id(&id, "author_not_found")?;
    let reader = browsing(api, principal).await?;
    let detail = browse::app_author(api, &reader, id.clone()).await?;
    let id = segment(&id);
    let mut out = feed(
        api,
        &format!("authors/{id}"),
        &format!("author:{id}"),
        &detail.name,
        ACQUISITION,
    );
    out.link("up", out.href("authors"), Some(NAVIGATION));
    for book in detail.books.iter().filter(|book| book.has_text()) {
        out.book(book.opds());
    }
    Ok(render(&out))
}

async fn search<S: Services>(api: &Arc<Api<S>>, principal: &str, parts: &Parts) -> Result<Response, Stop> {
    let query = utf16::trim(&param(parts, "q").unwrap_or_default()).to_owned();
    if utf16::utf16_len(&query) > MAX_QUERY {
        return Err(Stop::Fail(Error::Failure("invalid_catalog_query")));
    }
    let q = segment(&query);
    let mut out = feed(
        api,
        &format!("search?q={q}"),
        &format!("search:{q}"),
        &format!("Search: {query}"),
        ACQUISITION,
    );
    out.link("up", out.href(""), Some(NAVIGATION));
    if !query.is_empty() {
        let reader = browsing(api, principal).await?;
        let mut seen = std::collections::HashSet::new();
        for book in browse::app_search(api, &reader, query).await? {
            if book.has_text() && seen.insert(book.id.clone()) {
                out.book(book.opds());
            }
        }
    }
    Ok(render(&out))
}

async fn cover<S: Services>(api: &Arc<Api<S>>, principal: &str, id: &str) -> Result<Response, Stop> {
    provider_id(id, "book_not_found")?;
    let reader = browsing(api, principal).await?;
    let cover = book::book_cover(api, &reader, id, book::Which::Shown).await?;
    let mut reply = (StatusCode::OK, Body::from(cover.bytes)).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(cover.content_type));
    Ok(reply)
}

async fn file<S: Services>(api: &Arc<Api<S>>, access: &Access, id: &str) -> Result<Response, Stop> {
    provider_id(id, "book_not_found")?;
    let reader = on_behalf(api, &access.principal, Through::ReadingApp, Permission::Download).await?;
    let copy = prepare::prepare(api, &reader, id, prepare::Purpose::Background).await?;
    let original = prepare::routes::original_for(api, &reader, &copy.edition_id).await?;
    let (p, w, b, t) = (
        access.principal.clone(),
        access.password.clone(),
        id.to_owned(),
        utf16::take(&copy.title, 500).into_owned(),
    );
    api.db(move |store| {
        store.write(|tx| {
            let fetch = Fetch {
                principal: &p,
                password: &w,
                book: &b,
                title: &t,
            };
            S::AccountsReadingApps::downloaded(tx, &fetch, now())
        })
    })
    .await?;
    let opened = tokio::fs::File::open(&original.path).await.map_err(unsent)?;
    let mut reply = (
        StatusCode::OK,
        Body::from_stream(tokio_util::io::ReaderStream::new(opened)),
    )
        .into_response();
    let headers = reply.headers_mut();
    private(headers);
    let name = crate::opds::file_name(&copy.title);
    headers.insert(
        header::CONTENT_DISPOSITION,
        super::export::disposition(&name).map_err(|()| unsent("unsendable name"))?,
    );
    let tag = HeaderValue::from_str(&format!("\"{}\"", original.digest)).map_err(unsent)?;
    headers.insert(header::ETAG, tag);
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(EPUB));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(original.size));
    Ok(reply)
}

fn unsent(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "A reading app's download could not be sent");
    Stop::Fail(Error::Internal("the original could not be sent"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_match_the_opds_paths() {
        let get = |path: &str| route(&Method::GET, path).map(|r| format!("{r:?}"));
        assert_eq!(get("/opds").as_deref(), Some("Redirect"));
        assert_eq!(get("/opds/").as_deref(), Some("Root"));
        assert_eq!(get("/opds/series/a%20b").as_deref(), Some("SeriesBooks(\"a b\")"));
        assert_eq!(get("/opds/books/x/file").as_deref(), Some("File(\"x\")"));
        for other in [
            "/opdsx",
            "/opds/reading/",
            "/opds/series/",
            "/opds/books/x/y",
            "/opds/books/%FF/cover",
        ] {
            assert!(get(other).is_none(), "{other}");
        }
        assert!(route(&Method::HEAD, "/opds/").is_none());
    }

    #[test]
    fn downloads_are_named_as_the_vectors_name_them() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/opds/vectors.json");
        let vectors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for case in vectors["fileNames"].as_array().unwrap() {
            let name = crate::opds::file_name(case["title"].as_str().unwrap());
            let written = super::super::export::disposition(&name).unwrap();
            let expected = case["contentDisposition"].as_str().unwrap();
            let bytes: Vec<u8> = expected
                .chars()
                .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
                .collect();
            assert_eq!(written.as_bytes(), bytes.as_slice(), "{case}");
        }
    }
}
