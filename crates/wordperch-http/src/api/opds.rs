//! OPDS for other reading apps (Kotlin `opds/Opds.kt`, #129): Atom feeds of one reader's library under
//! `{base}/opds/`, signed in with a reading-app password from Settings, and each book's cover and EPUB.
//!
//! **The one `Authorization` header Rust reads.** The front door gives Kotlin every request that carries
//! `Authorization`, because Kotlin's API-key check runs on every path. That check acts only on a `Bearer` value, so a
//! request under `/opds` whose single `Authorization` header is `Basic …` (or that has none) never meets it and is
//! answered here ([`basic_only`]). The password is checked as `ReadingApps.authenticate` checks it: the login of an
//! unrevoked password whose reader is active in this library, the secret's SHA-256 compared in constant time (an
//! unknown login spends the same work), and its last use noted at most once a minute. Any other `Authorization`
//! header, a `Bearer` one included, still goes to Kotlin.
//!
//! **The `reading-apps` bucket**, 600 requests a minute for the installation, moves with these routes: every route
//! here spends from Rust's, refused sign-ins and the redirect included, before anything else. A request Rust hands
//! to Kotlin after that (see below) spends from Kotlin's bucket as well and carries Kotlin's count.
//!
//! **What stays in Kotlin.** A reader whose first catalogue sync hasn't finished is listed live from Kavita by
//! Kotlin, as for the reader's own screens: their shelves, series, writers and searches go to Kotlin, and so does a
//! `live.` cursor. A book the reader borrowed is read through the lender's access, in Kotlin. Search lists only the
//! matching books (`SearchResults.books`): the series, writers, spelling and people Kotlin works out beside them are
//! never shown in a feed, so Rust doesn't read them.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::{Error, now, reader};
use wordperch_domain::kotlin;
use wordperch_opds::{ACQUISITION, EPUB, Feed, NAVIGATION, Navigation, SEARCH_TYPE, segment};

use super::Api;
use super::account::{Call, Private, Stop, finish, library};
use super::catalog::{Reader, scheduled};
use super::support::private;
use super::{book, browse, prepare};

/// The longest cursor a feed passes on; a longer one starts the shelf again (`takeIf { it.length <= 200 }`).
const MAX_CURSOR: usize = 200;
/// The longest search, in UTF-16 units.
const MAX_QUERY: usize = 100;

/// One route below `{base}/opds`.
#[derive(Debug, Clone)]
pub(super) enum Route {
    /// `GET /opds`, sent on to `/opds/`.
    Redirect,
    Root,
    /// `/reading` with `reading`, else `/recent`.
    Shelf {
        reading: bool,
    },
    Series,
    SeriesBooks(String),
    Authors,
    AuthorBooks(String),
    OpenSearch,
    Search,
    Cover(String),
    File(String),
}

/// `local` is the path after the base path; `None` for anything Kotlin's routing doesn't match here.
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

/// Whether Rust may answer an OPDS request: no `Authorization` header, or one only, a `Basic` one, which Kotlin's
/// API-key check passes by. Anything else is Kotlin's.
pub(super) fn basic_only(headers: &HeaderMap) -> bool {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    match (values.next(), values.next()) {
        (None, _) => true,
        (Some(value), None) => value
            .to_str()
            .is_ok_and(|v| v.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("Basic "))),
        _ => false,
    }
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    if matches!(route, Route::Redirect) {
        return Ok(redirect(api));
    }
    let result = answer(api, &call.parts, route).await;
    // `app()` makes the reply private first, so a failure after it carries the private headers twice.
    finish(call, Private::Before, result)
}

/// `respondRedirectToRoot`: an empty 301, before any sign-in.
fn redirect(api: &Api) -> Response {
    let mut reply = StatusCode::MOVED_PERMANENTLY.into_response();
    if let Ok(location) = HeaderValue::from_str(&format!("{}/opds/", api.base)) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    reply
}

/// `app()`, then the route.
async fn answer(api: &Arc<Api>, parts: &Parts, route: Route) -> Result<Response, Stop> {
    library(api).await?;
    if !plain_query(&parts.uri) {
        return Err(Stop::Forward);
    }
    let cursor = param(parts, "cursor").filter(|c| kotlin::utf16_len(c) <= MAX_CURSOR);
    if matches!(route, Route::Shelf { .. }) && cursor.as_deref().is_some_and(|c| c.starts_with("live.")) {
        return Err(Stop::Forward);
    }
    let access = authenticate(api, parts).await?;
    let principal = access.principal.as_str();
    match route {
        Route::Redirect | Route::Root => Ok(root(api)),
        Route::Shelf { reading } => shelf(api, principal, reading, cursor.as_deref()).await,
        Route::Series => series(api, principal).await,
        Route::SeriesBooks(id) => series_books(api, principal, id).await,
        Route::Authors => authors(api, principal).await,
        Route::AuthorBooks(id) => author_books(api, principal, id).await,
        Route::OpenSearch => Ok(reply(wordperch_opds::open_search(&api.base), SEARCH_TYPE)),
        Route::Search => search(api, principal, parts).await,
        Route::Cover(id) => cover(api, principal, &id).await,
        Route::File(id) => file(api, &access, &id).await,
    }
}

/// Whether every escape in the query is one Ktor decodes to UTF-8; a query it would refuse is Kotlin's to answer.
fn plain_query(uri: &axum::http::Uri) -> bool {
    let Some(query) = uri.query() else { return true };
    let bytes = query.as_bytes();
    let escapes = bytes.iter().enumerate().filter(|(_, b)| **b == b'%').all(|(i, _)| {
        bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit) && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
    });
    escapes && percent_encoding::percent_decode_str(query).decode_utf8().is_ok()
}

fn param(parts: &Parts, name: &str) -> Option<String> {
    super::support::query(&parts.uri, name).map(std::borrow::Cow::into_owned)
}

/// The reader an app password proves (`AppAccess`).
struct Access {
    principal: String,
    password: String,
}

/// `ReadingApps.basic` then `Library.appAccess`, or the 401 that asks for a reading-app password.
async fn authenticate(api: &Arc<Api>, parts: &Parts) -> Result<Access, Stop> {
    let header = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    let Some((login, secret)) = wordperch_opds::basic(header) else {
        return Err(refused());
    };
    let access = api
        .db(move |store| store.write(|tx| access(tx, &login, &secret, now())))
        .await?;
    access.ok_or_else(refused)
}

/// `ReadingApps.authenticate`, in one transaction.
fn access(db: &Connection, login: &str, secret: &str, now: i64) -> wordperch_accounts::Result<Option<Access>> {
    let row = match reader::active_connection(db)? {
        Some(connection) => db
            .query_row(
                "SELECT p.id, p.principal_id, p.verifier, p.last_used_at FROM reading_app_password p
                 JOIN library_reader r ON r.id=p.principal_id
                 WHERE p.login=? AND p.revoked_at IS NULL AND r.active=1 AND r.connection_id=?",
                [login, connection.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Vec<u8>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                    ))
                },
            )
            .optional()?,
        None => None,
    };
    let Some((id, principal, verifier, last)) = row else {
        // Spend the same work on an unknown login as on a known one.
        let _ = wordperch_crypto::tokens::verifier_matches(secret, &[0; 32]);
        return Ok(None);
    };
    if !wordperch_crypto::tokens::verifier_matches(secret, &verifier) {
        return Ok(None);
    }
    if now - last.unwrap_or(0) >= 60 {
        db.execute(
            "UPDATE reading_app_password SET last_used_at=? WHERE id=?",
            params![now, id],
        )?;
    }
    Ok(Some(Access {
        principal,
        password: id,
    }))
}

/// The 401 `app()` answers: private, with the realm to sign in to.
fn refused() -> Stop {
    let mut reply = (StatusCode::UNAUTHORIZED, wordperch_opds::SIGN_IN).into_response();
    let headers = reply.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    private(headers);
    headers.insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static(wordperch_opds::REALM),
    );
    Stop::Reply(reply)
}

/// A feed's frame, made now.
fn feed(api: &Api, path: &str, id: &str, title: &str, kind: &str) -> Feed {
    Feed::new(&api.base, path, &format!("urn:wordperch:opds:{id}"), title, kind, now())
}

/// A feed or the `OpenSearch` document, private, in `kind` with its charset.
fn reply(body: String, kind: &str) -> Response {
    let mut reply = (StatusCode::OK, body).into_response();
    private(reply.headers_mut());
    if let Ok(value) = HeaderValue::from_str(&wordperch_opds::content_type(kind)) {
        reply.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    reply
}

fn render(feed: &Feed) -> Response {
    reply(feed.render(), &feed.kind)
}

/// `GET /opds/`: the shelves and lists a reading app starts from.
fn root(api: &Api) -> Response {
    let mut out = feed(api, "", "root", "WordPerch", NAVIGATION);
    let entries = [
        (
            "reading",
            "Continue reading",
            "Books you're reading",
            ACQUISITION,
            "subsection",
        ),
        (
            "recent",
            "Recently added",
            "The newest books in your libraries",
            ACQUISITION,
            "http://opds-spec.org/sort/new",
        ),
        (
            "series",
            "Series",
            "Every series you can read",
            NAVIGATION,
            "subsection",
        ),
        (
            "authors",
            "Authors",
            "Every writer in your libraries",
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

/// `GET /opds/reading` and `/opds/recent`: a page of books, newest first, with the next page's link.
async fn shelf(api: &Arc<Api>, principal: &str, reading: bool, cursor: Option<&str>) -> Result<Response, Stop> {
    let reader = scheduled(api, principal).await?;
    let (path, title, status) = if reading {
        ("reading", "Continue reading", "reading")
    } else {
        ("recent", "Recently added", "all")
    };
    let (books, next) = browse::app_shelf(api, &reader, status, cursor).await?;
    let mut out = feed(api, path, path, title, ACQUISITION);
    out.link("up", out.href(""), Some(NAVIGATION));
    if let Some(next) = next {
        let href = out.href(&format!("{path}?cursor={}", segment(&next)));
        out.link("next", href, Some(ACQUISITION));
    }
    for book in &books {
        out.book(book.opds());
    }
    Ok(render(&out))
}

/// "1 book", "3 books".
fn counted(n: i64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The reader for a feed of their library, checked ready first: a catalogue that isn't is Kotlin's to list live.
async fn ready_reader(api: &Arc<Api>, principal: &str) -> Result<Reader, Stop> {
    let reader = scheduled(api, principal).await?;
    browse::require_ready(api, &reader).await?;
    Ok(reader)
}

/// `GET /opds/series`.
async fn series(api: &Arc<Api>, principal: &str) -> Result<Response, Stop> {
    let reader = ready_reader(api, principal).await?;
    let all = browse::series_list(api, &reader).await?;
    let mut out = feed(api, "series", "series", "Series", NAVIGATION);
    out.link("up", out.href(""), Some(NAVIGATION));
    for s in all {
        let about: Vec<String> = [s.books.map(|n| counted(n, "book", "books")), s.author]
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

/// `GET /opds/authors`.
async fn authors(api: &Arc<Api>, principal: &str) -> Result<Response, Stop> {
    let reader = ready_reader(api, principal).await?;
    let all = browse::author_list(api, &reader).await?;
    let mut out = feed(api, "authors", "authors", "Authors", NAVIGATION);
    out.link("up", out.href(""), Some(NAVIGATION));
    for a in all {
        let series = a.series.filter(|n| *n > 0).map(|n| counted(n, "series", "series"));
        let about: Vec<String> = [a.books.map(|n| counted(n, "book", "books")), series]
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

/// `providerIdParam`, or `missing`.
fn provider_id(id: &str, missing: &'static str) -> Result<(), Stop> {
    if browse::provider_id(id) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure(missing)))
    }
}

/// `GET /opds/series/{id}`: the series' books in order.
async fn series_books(api: &Arc<Api>, principal: &str, id: String) -> Result<Response, Stop> {
    provider_id(&id, "series_not_found")?;
    let reader = scheduled(api, principal).await?;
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
    for book in &detail.books {
        out.book(book.opds());
    }
    Ok(render(&out))
}

/// `GET /opds/authors/{id}`: the writer's books, series first.
async fn author_books(api: &Arc<Api>, principal: &str, id: String) -> Result<Response, Stop> {
    provider_id(&id, "author_not_found")?;
    let reader = scheduled(api, principal).await?;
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
    for book in &detail.books {
        out.book(book.opds());
    }
    Ok(render(&out))
}

/// `GET /opds/search?q=`: the books that match, best first; an empty search is an empty feed.
async fn search(api: &Arc<Api>, principal: &str, parts: &Parts) -> Result<Response, Stop> {
    let query = kotlin::trim(&param(parts, "q").unwrap_or_default()).to_owned();
    if kotlin::utf16_len(&query) > MAX_QUERY {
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
        let reader = scheduled(api, principal).await?;
        // The top book is the first of the books, so the books alone are the feed.
        let mut seen = std::collections::HashSet::new();
        for book in browse::app_search(api, &reader, query).await? {
            if seen.insert(book.id.clone()) {
                out.book(book.opds());
            }
        }
    }
    Ok(render(&out))
}

/// `GET /opds/books/{id}/cover`: Kavita's cover, as the reader's own screens get it, but never put on the wall.
async fn cover(api: &Arc<Api>, principal: &str, id: &str) -> Result<Response, Stop> {
    provider_id(id, "book_not_found")?;
    let reader = scheduled(api, principal).await?;
    let cover = book::book_cover(api, &reader, id).await?;
    let mut reply = (StatusCode::OK, Body::from(cover.bytes)).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(cover.content_type));
    Ok(reply)
}

/// `GET /opds/books/{id}/file`: the book prepared as for reading, then its original, noted against the password,
/// sent whole as an EPUB named after the book.
async fn file(api: &Arc<Api>, access: &Access, id: &str) -> Result<Response, Stop> {
    provider_id(id, "book_not_found")?;
    let reader = scheduled(api, &access.principal).await?;
    let copy = prepare::prepare(api, &reader, id, true).await?;
    let original = prepare::routes::original_for(api, &reader, &copy.edition_id).await?;
    let (p, w, b, t) = (
        access.principal.clone(),
        access.password.clone(),
        id.to_owned(),
        kotlin::take(&copy.title, 500).into_owned(),
    );
    api.db(move |store| {
        store.write(|tx| {
            tx.execute(
                "INSERT INTO reading_app_download(principal_id,password_id,book_id,title,downloaded_at) \
                 VALUES(?,?,?,?,?)",
                params![p, w, b, t, now()],
            )?;
            Ok(())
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
    let name = wordperch_opds::file_name(&copy.title);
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
    fn routes_match_kotlins() {
        let get = |path: &str| route(&Method::GET, path).map(|r| format!("{r:?}"));
        assert_eq!(get("/opds").as_deref(), Some("Redirect"));
        assert_eq!(get("/opds/").as_deref(), Some("Root"));
        assert_eq!(get("/opds/series/a%20b").as_deref(), Some("SeriesBooks(\"a b\")"));
        assert_eq!(get("/opds/books/x/file").as_deref(), Some("File(\"x\")"));
        for kotlins in [
            "/opdsx",
            "/opds/reading/",
            "/opds/series/",
            "/opds/books/x/y",
            "/opds/books/%FF/cover",
        ] {
            assert!(get(kotlins).is_none(), "{kotlins}");
        }
        assert!(route(&Method::HEAD, "/opds/").is_none());
    }

    #[test]
    fn only_basic_or_no_authorization_is_answered() {
        let with = |values: &[&str]| {
            let mut headers = HeaderMap::new();
            for v in values {
                headers.append(header::AUTHORIZATION, HeaderValue::from_str(v).unwrap());
            }
            basic_only(&headers)
        };
        assert!(with(&[]));
        assert!(with(&["Basic abc"]));
        assert!(with(&["bAsIc abc"]));
        assert!(!with(&["Bearer wpk_abc"]));
        assert!(!with(&["Basic"]));
        assert!(!with(&["Basic a", "Basic b"]));
        let mut latin = HeaderMap::new();
        latin.insert(header::AUTHORIZATION, HeaderValue::from_bytes(b"Basic \xe9").unwrap());
        assert!(!basic_only(&latin));
    }

    /// The download's `Content-Disposition`, as Kotlin wrote it for each title in the OPDS vectors.
    #[test]
    fn downloads_are_named_as_kotlin_names_them() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/opds/vectors.json");
        let vectors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for case in vectors["fileNames"].as_array().unwrap() {
            let name = wordperch_opds::file_name(case["title"].as_str().unwrap());
            let written = super::super::export::disposition(&name).unwrap();
            let expected = case["contentDisposition"].as_str().unwrap();
            // Netty writes a header's characters as Latin-1 bytes.
            let bytes: Vec<u8> = expected
                .chars()
                .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
                .collect();
            assert_eq!(written.as_bytes(), bytes.as_slice(), "{case}");
        }
    }

    #[test]
    fn queries_ktor_refuses_go_to_kotlin() {
        let plain = |q: &str| plain_query(&format!("/opds/search?{q}").parse().unwrap());
        assert!(plain("q=a%20b+c"));
        assert!(plain("q=%C3%A9"));
        assert!(!plain("q=%zz"));
        assert!(!plain("q=%2"));
        assert!(!plain("q=%FF"));
    }
}
