//! The routes that open a book's file (Kotlin `content/CatalogRoutes.kt` `prepare`, `reading/ReadingRoutes.kt`
//! `markup`, `image`, `pages`, `content-link` and `content`, and their paired-TV twins in
//! `display/DisplayRoutes.kt`): preparing a book, a chapter's markup, a picture, a PDF's layout, pages and words,
//! and the original itself, by the reader's session or a one-time link.
//!
//! Each refuses in Kotlin's order, with the private headers once or twice as Kotlin sends them. An edition whose
//! pages only the Kotlin server read (`wp-pdf-text-1`) answers `edition_requires_prepare`, as Kotlin answered for
//! this server's `wp-pdf-text-2`, so the reader prepares the book again and opens this server's own edition. A
//! comic's `wp-comic-1` edition was read alike by both servers, and is served here.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::OptionalExtension as _;
use serde_json::json;
use wordperch_accounts::{Error, now};
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_domain::kotlin;

use super::format::{self, Format, Unread};
use super::{files, lock, pages};
use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, finish, library, ok, token, trusted, untrusted};
use crate::api::book::{checked_edition, in_edition, refused};
use crate::api::catalog::{Reader, reader};
use crate::api::reading::param;
use crate::api::support::private;

/// One route, by method and path. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    Prepare(String),
    Markup {
        display: bool,
        edition: String,
    },
    Image {
        display: bool,
        edition: String,
    },
    Layout {
        display: bool,
        edition: String,
    },
    Page {
        display: bool,
        edition: String,
        page: String,
    },
    Words {
        display: bool,
        edition: String,
        page: String,
    },
    ContentLink(String),
    Content(String),
}

/// `POST books/{id}/prepare`; `local` is the path after `/api/v2/`.
pub(in crate::api) fn book_route(method: &Method, local: &str) -> Option<Route> {
    let book = local.strip_prefix("books/")?.strip_suffix("/prepare")?;
    (method == Method::POST).then(|| crate::api::segment(book).map(Route::Prepare))?
}

/// The routes under `editions/{edition}/`; `action` is the path after it.
pub(in crate::api) fn edition_route(method: &Method, display: bool, edition: &str, action: &str) -> Option<Route> {
    let edition = edition.to_owned();
    Some(match (method, action) {
        (&Method::GET, "markup") => Route::Markup { display, edition },
        (&Method::GET, "image") => Route::Image { display, edition },
        (&Method::GET, "pages") => Route::Layout { display, edition },
        (&Method::POST, "content-link") if !display => Route::ContentLink(edition),
        (&Method::GET, "content") if !display => Route::Content(edition),
        (&Method::GET, pages) => {
            let rest = pages.strip_prefix("pages/")?;
            match rest.split_once('/') {
                Some((page, "words")) => Route::Words {
                    display,
                    edition,
                    page: crate::api::segment(page)?,
                },
                Some(_) => return None,
                None => Route::Page {
                    display,
                    edition,
                    page: crate::api::segment(rest)?,
                },
            }
        }
        _ => return None,
    })
}

/// Answers a route, or gives the request back unanswered (`Api::fallback` answers Ktor's bare 500).
pub(in crate::api) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    let p = &call.parts;
    let (private, result) = match route {
        Route::Prepare(book) => (Private::Before, prepare(api, p, book).await),
        Route::Markup { display, edition } => (Private::Before, markup(api, p, display, edition).await),
        Route::Image { display, edition } => (Private::After, image(api, p, display, edition).await),
        Route::Layout { display, edition } => (Private::Before, layout(api, p, display, edition).await),
        Route::Page { display, edition, page } => (Private::After, page_image(api, p, display, edition, &page).await),
        Route::Words { display, edition, page } => (Private::Before, words(api, p, display, edition, &page).await),
        Route::ContentLink(edition) => (Private::After, content_link(api, p, edition).await),
        Route::Content(edition) => (Private::After, content(api, p, edition).await),
    };
    finish(call, private, result)
}

fn unread(stop: Unread) -> Stop {
    match stop {
        Unread::Reader(code) => refused(code),
        Unread::Internal(why) => super::internal(why),
    }
}

/// `POST /books/{id}/prepare`: the Origin must be one of the server's own, then the library must be served.
async fn prepare(api: &Arc<Api>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let copy = super::prepare(api, &reader, &book, true).await?;
    Ok(ok(&copy))
}

/// What a route reads a prepared book through (`preparedFile`).
struct Prepared {
    reader: Reader,
    digest: String,
    title: String,
}

/// `preparedFile`: the reader may read the edition, which this server reads, and its original is kept.
async fn prepared_file(api: &Arc<Api>, reader: Reader, edition: &str) -> Result<Prepared, Stop> {
    let opened = checked_edition(api, &reader, edition, false).await?;
    let e = edition.to_owned();
    let (digest, version) = in_edition(api, &reader, move |db, _, _| {
        Ok(db.query_row(
            "SELECT source_sha256, text_version FROM reading_edition WHERE id=?",
            [&e],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )?)
    })
    .await?;
    if !wordperch_library::offline::is_digest(&digest) {
        return Err(Stop::Fail(Error::Internal("an edition's digest is malformed")));
    }
    if version == pdf::KOTLIN_TEXT_VERSION {
        return Err(refused("edition_requires_prepare"));
    }
    if !files::is_file(&api.prepare.dirs.original(&digest)) {
        return Err(refused("edition_requires_prepare"));
    }
    Ok(Prepared {
        reader,
        digest,
        title: opened.title,
    })
}

/// The reader, by the reader's token or the TV's, read after the route's own checks.
async fn signed(api: &Arc<Api>, token: Option<String>, display: bool) -> Result<Reader, Stop> {
    reader(api, token, display).await
}

/// A query value the route takes: not blank and at most 512 UTF-16 units, else `invalid_markup`, refused before the
/// reply is private.
fn bounded(parts: &Parts, name: &str) -> Result<String, Stop> {
    param(parts, name)
        .filter(|v| !kotlin::is_blank(v) && kotlin::utf16_len(v) <= 512)
        .ok_or_else(|| Stop::Reply(crate::api::support::failure(&Error::Failure("invalid_markup"))))
}

/// `GET /editions/{edition}/markup?href=`: a chapter's headings, emphasis, notes and pictures, kept for the books
/// read lately.
async fn markup(api: &Arc<Api>, parts: &Parts, display: bool, edition: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let href = bounded(parts, "href")?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let key = format!("{}\n{href}", prepared.digest);
    if let Some(found) = api.prepare.pages.markup(&key) {
        return Ok(json_body(found.as_str().to_owned()));
    }
    let (state, digest) = (api.clone(), prepared.digest.clone());
    let found = tokio::task::spawn_blocking(move || chapter_markup(&state, &digest, &href))
        .await
        .map_err(super::internal)?
        .map_err(unread)?;
    let found = Arc::new(found);
    api.prepare.pages.keep_markup(key, found.clone());
    Ok(json_body(found.as_str().to_owned()))
}

/// `readable`: the EPUB to read a kept original through, the original itself or the EPUB made from a KEPUB or FB2.
/// One that has gone (a restore, a cleared cache) is made again; the conversion gives the same bytes every time.
fn readable(api: &Api, digest: &str, kind: Format) -> Result<std::path::PathBuf, Unread> {
    let original = api.prepare.dirs.original(digest);
    let Format::Ebook(ebook) = kind else {
        return Ok(original);
    };
    let target = api.prepare.dirs.converted(digest);
    if !files::is_file(&target) {
        let _converting = lock(&api.prepare.converting);
        if !files::is_file(&target) {
            ebooks::convert(&original, ebook, &target).map_err(|e| Unread::Internal(e.to_string()))?;
        }
    }
    Ok(target)
}

/// A chapter's markup as Ktor answers it: every field of every mark, a null for one it lacks
/// (`ContentNegotiation`'s `json()` writes defaults and nulls), where the stored form leaves them out.
#[derive(serde::Deserialize, serde::Serialize)]
struct MarkupReply {
    href: String,
    marks: Vec<MarkReply>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct MarkReply {
    start: i64,
    end: i64,
    kind: String,
    level: Option<i64>,
    note: Option<String>,
    image: Option<String>,
    alt: Option<String>,
}

/// A book's layout as Ktor answers it (`PdfLayout`): a PDF's with `comic` false and no direction, series or
/// number, as nulls. The text, widths and pages are kept as written.
#[derive(serde::Deserialize, serde::Serialize)]
struct LayoutReply<'a> {
    #[serde(borrow)]
    text: &'a serde_json::value::RawValue,
    #[serde(borrow)]
    widths: &'a serde_json::value::RawValue,
    #[serde(borrow)]
    pages: &'a serde_json::value::RawValue,
    #[serde(default)]
    comic: bool,
    direction: Option<String>,
    series: Option<String>,
    number: Option<String>,
}

/// The stored layout `json` as the route answers it ([`LayoutReply`]).
fn layout_reply(json: &str) -> Result<String, Unread> {
    let reply: LayoutReply<'_> = serde_json::from_str(json).map_err(|e| Unread::Internal(e.to_string()))?;
    serde_json::to_string(&reply).map_err(|e| Unread::Internal(e.to_string()))
}

/// A chapter's markup, written as it is stored, as the route answers it ([`MarkupReply`]).
fn markup_reply(json: &str) -> Result<String, Unread> {
    let reply: MarkupReply = serde_json::from_str(json).map_err(|e| Unread::Internal(e.to_string()))?;
    serde_json::to_string(&reply).map_err(|e| Unread::Internal(e.to_string()))
}

/// `Pdf.markup` or `Epub.markup`, as the reply's JSON. A comic is no EPUB, so it has no marks.
fn chapter_markup(api: &Api, digest: &str, href: &str) -> Result<String, Unread> {
    markup_reply(&stored_markup(api, digest, href)?)
}

fn stored_markup(api: &Api, digest: &str, href: &str) -> Result<String, Unread> {
    let original = api.prepare.dirs.original(digest);
    let kind = format::kept(&original).map_err(|e| Unread::Internal(e.to_string()))?;
    match kind {
        Format::Pdf => {
            let helper = api
                .prepare
                .helper
                .as_ref()
                .ok_or(Unread::Internal("no content helper".into()))?;
            let book = pdf::read(helper, &original).map_err(|e| format::pdf_failure(&e))?;
            Ok(book.markup_json(href))
        }
        Format::Epub | Format::Ebook(_) | Format::Refused(_) => {
            let marks = epub::markup(&readable(api, digest, kind)?, href);
            Ok(epub::ChapterMarkup { href, marks: &marks }.to_json())
        }
        Format::Comic(_) => Ok(comic::ComicBook::markup_json(href)),
    }
}

/// A JSON body already written, private, as Ktor's `respond` sends one.
fn json_body(body: String) -> Response {
    let mut reply = (StatusCode::OK, Body::from(body)).into_response();
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    private(reply.headers_mut());
    reply
}

/// `GET /editions/{edition}/image?path=`: a picture the book lists, private once found.
async fn image(api: &Arc<Api>, parts: &Parts, display: bool, edition: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let entry = bounded(parts, "path")?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let (state, digest) = (api.clone(), prepared.digest.clone());
    let found = tokio::task::spawn_blocking(move || {
        let original = state.prepare.dirs.original(&digest);
        match format::kept(&original) {
            Ok(kind) => Ok(epub::image(&readable(&state, &digest, kind).map_err(unread)?, &entry)),
            Err(e) => Err(super::internal(e)),
        }
    })
    .await
    .map_err(super::internal)??;
    let (bytes, media) = found.ok_or_else(|| refused("image_not_found"))?;
    let mut reply = (StatusCode::OK, Body::from(bytes)).into_response();
    private(reply.headers_mut());
    let media = HeaderValue::from_str(&media).map_err(super::internal)?;
    reply.headers_mut().insert(header::CONTENT_TYPE, media);
    Ok(reply)
}

/// `GET /editions/{edition}/pages`: a PDF's pages, for reading it in its original layout.
async fn layout(api: &Arc<Api>, parts: &Parts, display: bool, edition: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let layout = pages::layout(api, &prepared.digest).await.map_err(unread)?;
    Ok(json_body(layout_reply(&layout.json).map_err(unread)?))
}

/// Kotlin's `toIntOrNull()` for a page or a width; anything else is `invalid_page_request`.
fn number(raw: Option<&str>) -> Result<i32, Stop> {
    raw.and_then(|r| r.parse::<i32>().ok())
        .ok_or_else(|| refused("invalid_page_request"))
}

/// `GET /editions/{edition}/pages/{page}?width=`: the page drawn once and kept; a reader that has it gets a 304.
async fn page_image(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    edition: String,
    page: &str,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let page = number(Some(page))?;
    let width = number(param(parts, "width").as_deref())?;
    let width = u32::try_from(width)
        .ok()
        .filter(|w| pdf::PAGE_WIDTHS.contains(w))
        .ok_or_else(|| refused("invalid_page_request"))?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let layout = pages::layout(api, &prepared.digest).await.map_err(unread)?;
    let page = usize::try_from(page)
        .ok()
        .filter(|p| (1..=layout.pages.len()).contains(p))
        .ok_or_else(|| refused("page_not_found"))?;
    let tag = layout.tag(&prepared.digest, page, width);
    let known = parts.headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok());
    if known == Some(tag.as_str()) {
        return Ok(page_reply(StatusCode::NOT_MODIFIED, &tag, None));
    }
    let (drawn, bytes) = pages::page(api, &prepared.digest, &layout, page, width)
        .await
        .map_err(unread)?;
    if drawn && layout.pages.len() > 1 {
        let title = Some(prepared.title.clone());
        pages::queue_rest(api, &prepared.reader.grant.id, &prepared.digest, width, title).await;
    }
    Ok(page_reply(StatusCode::OK, &tag, Some((bytes, layout.media_type()))))
}

/// `respondPage`: kept a week by the reader's own device, tagged by its page.
fn page_reply(status: StatusCode, tag: &str, body: Option<(Vec<u8>, &'static str)>) -> Response {
    let mut reply = match body {
        Some((bytes, media)) => {
            let mut reply = (status, Body::from(bytes)).into_response();
            reply
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(media));
            reply
        }
        None => status.into_response(),
    };
    let headers = reply.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=604800"),
    );
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Ok(tag) = HeaderValue::from_str(tag) {
        headers.insert(header::ETAG, tag);
    }
    reply
}

/// `GET /editions/{edition}/pages/{page}/words`: the words on a page and where each is in its chapter.
async fn words(api: &Arc<Api>, parts: &Parts, display: bool, edition: String, page: &str) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let page = number(Some(page))?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let layout = pages::layout(api, &prepared.digest).await.map_err(unread)?;
    let at = usize::try_from(page)
        .ok()
        .filter(|p| (1..=layout.pages.len()).contains(p))
        .ok_or_else(|| refused("page_not_found"))?;
    if !layout.text {
        let empty = pdf::PdfWords {
            href: layout.pages[at - 1].clone(),
            words: Vec::new(),
        };
        return Ok(json_body(empty.to_json()));
    }
    let found = pages::words(api, &prepared.digest, at).await.map_err(unread)?;
    Ok(json_body(found))
}

/// The original as it is downloaded (`OriginalEpub`).
pub(in crate::api) struct Original {
    pub(in crate::api) path: std::path::PathBuf,
    pub(in crate::api) digest: String,
    pub(in crate::api) size: u64,
    pdf: bool,
    /// A KEPUB or FB2, downloaded as it came rather than as the EPUB made from it.
    ebook: Option<ebooks::Format>,
    comic: Option<comic::Kind>,
    title: Option<String>,
}

impl Original {
    fn media_type(&self) -> &'static str {
        match (self.ebook, self.comic) {
            (Some(ebook), _) => ebook.content_type(),
            (None, Some(comic::Kind::Zip)) => "application/vnd.comicbook+zip",
            (None, Some(comic::Kind::SevenZip)) => "application/x-cb7",
            (None, Some(comic::Kind::Rar)) => "application/vnd.comicbook-rar",
            (None, None) if self.pdf => "application/pdf",
            (None, None) => "application/epub+zip",
        }
    }

    /// A file name from the book's title, safe on every system, with the format's own extension.
    fn file_name(&self) -> String {
        let kept: String = self
            .title
            .as_deref()
            .unwrap_or_default()
            .chars()
            .filter(|c| kotlin::is_letter(*c) || kotlin::is_number(*c) || " ._'-".contains(*c))
            .collect();
        let mut spaced = String::with_capacity(kept.len());
        for c in kept.chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r') {
                if !spaced.ends_with(' ') {
                    spaced.push(' ');
                }
            } else {
                spaced.push(c);
            }
        }
        let cut = kotlin::take(kotlin::trim(&spaced), 80);
        let name = cut.trim_matches(|c| c == '.' || c == ' ');
        let name = if self.title.is_some() && !name.is_empty() {
            name
        } else {
            "book"
        };
        let extension = match (self.ebook, self.comic) {
            (Some(ebook), _) => ebook.extension(),
            (None, Some(comic::Kind::Zip)) => ".cbz",
            (None, Some(comic::Kind::SevenZip)) => ".cb7",
            (None, Some(comic::Kind::Rar)) => ".cbr",
            (None, None) if self.pdf => ".pdf",
            (None, None) => ".epub",
        };
        format!("{name}{extension}")
    }
}

/// `originalFor`: a borrowed book is read here, never downloaded; the kept original must still be whole.
pub(in crate::api) async fn original_for(api: &Arc<Api>, reader: &Reader, edition: &str) -> Result<Original, Stop> {
    let (p, e) = (reader.grant.id.clone(), edition.to_owned());
    let borrowed = api
        .db(move |store| {
            store.write(|tx| {
                let work: Option<String> = tx
                    .query_row("SELECT series_id FROM reading_edition WHERE id=?", [&e], |r| r.get(0))
                    .optional()?;
                Ok(match work {
                    Some(work) => wordperch_library::loans::open(tx, &p, &work, now())?.is_some(),
                    None => false,
                })
            })
        })
        .await?;
    if borrowed {
        return Err(refused("download_denied"));
    }
    checked_edition(api, reader, edition, false).await?;
    let e = edition.to_owned();
    let (digest, title) = in_edition(api, reader, move |db, _, _| {
        let digest: String = db.query_row("SELECT source_sha256 FROM reading_edition WHERE id=?", [&e], |r| {
            r.get(0)
        })?;
        let fields: Option<String> = db
            .query_row("SELECT fields FROM edition_metadata WHERE edition_id=?", [&e], |r| {
                r.get(0)
            })
            .optional()?;
        let title = fields
            .and_then(|f| serde_json::from_str::<serde_json::Value>(&f).ok())
            .and_then(|v| v.get("title").and_then(serde_json::Value::as_str).map(str::to_owned));
        Ok((digest, title))
    })
    .await?;
    if !wordperch_library::offline::is_digest(&digest) {
        return Err(Stop::Fail(Error::Internal("an edition's digest is malformed")));
    }
    let (state, d) = (api.clone(), digest.clone());
    let checked = tokio::task::spawn_blocking(move || whole(&state, &d))
        .await
        .map_err(super::internal)?;
    let Some((size, kind)) = checked else {
        lock(&api.prepare.verified).retain(|_, v| v.digest != digest);
        return Err(refused("edition_requires_prepare"));
    };
    Ok(Original {
        path: api.prepare.dirs.original(&digest),
        digest,
        size,
        pdf: kind == Format::Pdf,
        ebook: match kind {
            Format::Ebook(ebook) => Some(ebook),
            _ => None,
        },
        comic: match kind {
            Format::Comic(kind) => Some(kind),
            _ => None,
        },
        title,
    })
}

/// The kept original's size and format when it is there, at most the largest original, and still has its digest.
fn whole(api: &Api, digest: &str) -> Option<(u64, Format)> {
    use sha2::Digest as _;
    use std::io::Read as _;
    let path = api.prepare.dirs.original(digest);
    if !files::is_file(&path) {
        return None;
    }
    let size = std::fs::metadata(&path).ok()?.len();
    if !(1..=wordperch_kavita::MAX_ORIGINAL_BYTES).contains(&size) {
        return None;
    }
    let mut hasher = sha2::Sha256::new();
    let mut file = std::fs::File::open(&path).ok()?;
    let mut buffer = vec![0_u8; 32 * 1024];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if wordperch_content::blocks::hex(&hasher.finalize()) != digest {
        return None;
    }
    Some((size, format::kept(&path).ok()?))
}

/// `POST /editions/{edition}/content-link`: a one-time link to the original for the next five minutes, for a
/// device's own browser, which doesn't share the app's sign-in. The reader must be able to open the book now.
async fn content_link(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = signed(api, token, false).await?;
    original_for(api, &reader, &edition).await?;
    let now = now();
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|e| Stop::Fail(Error::Random(e.to_string())))?;
    {
        let mut tickets = lock(&api.prepare.tickets);
        tickets.retain(|_, (_, _, expires)| *expires >= now);
        tickets.insert(ticket.clone(), (reader, edition.clone(), now + 300));
    }
    Ok(ok(
        &json!({ "path": format!("api/v2/editions/{edition}/content?ticket={ticket}") }),
    ))
}

/// `GET /editions/{edition}/content`: the original, by a link's ticket or the reader's session, one range at most.
async fn content(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    library(api).await.map_err(|stop| match stop {
        Stop::Fail(e) => Stop::Reply(crate::api::support::failure(&e)),
        other => other,
    })?;
    let ticket = param(parts, "ticket").filter(|t| kotlin::utf16_len(t) == 43);
    let original = if let Some(ticket) = ticket {
        let taken = lock(&api.prepare.tickets).remove(&ticket);
        let (reader, wanted, expires) = taken.ok_or_else(|| refused("sign_in_required"))?;
        if wanted != edition || expires < now() {
            return Err(refused("sign_in_required"));
        }
        original_for(api, &reader, &edition).await?
    } else {
        let token = token(api, parts, false).await?;
        let reader = signed(api, token, false).await?;
        original_for(api, &reader, &edition).await?
    };
    let file = super::ranges::File {
        path: &original.path,
        size: original.size,
        tag: &original.digest,
        media: original.media_type(),
        name: &original.file_name(),
    };
    super::ranges::reply(parts, &file).await
}
