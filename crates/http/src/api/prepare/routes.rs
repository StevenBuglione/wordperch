use wordperch_reading_api::edition::Edition as _;
mod replies;

use std::sync::Arc;
use wordperch_library_api::loans::Loans as _;
use wordperch_library_api::offline::Offline as _;

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_core::utf16;
use wordperch_store::{Error, now};

use super::format::{self, Format, Unread};
use super::{files, lock, pages};
use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::{Call, Private, Stop, early, finish, library, ok, token, trusted, untrusted};
use crate::api::book::{Pick, checked_edition, in_edition, refused};
use crate::api::catalog::{Reader, reader};
use crate::api::reading::param;
use crate::api::support::private;
use replies::{layout_reply, markup_reply};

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

pub(in crate::api) fn book_route(method: &Method, local: &str) -> Option<Route> {
    let book = local.strip_prefix("books/")?.strip_suffix("/prepare")?;
    (method == Method::POST).then(|| crate::api::segment(book).map(Route::Prepare))?
}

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

pub(in crate::api) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    request: Request,
    route: Route,
) -> Result<Response, Request> {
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
    Ok(finish(private, result))
}

pub(in crate::api) async fn fitted<S: Services>(
    api: &Arc<Api<S>>,
    bytes: Vec<u8>,
    media: &str,
    width: u32,
) -> Result<Vec<u8>, Stop> {
    let drawn = pages::fitted(api, bytes, media.to_owned(), width).await;
    drawn.map(|(bytes, _)| bytes).map_err(unread)
}

fn unread(stop: Unread) -> Stop {
    match stop {
        Unread::Reader(code) => refused(code),
        Unread::Internal(why) => super::internal(why),
    }
}

async fn prepare<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let purpose = match param(parts, "opening").as_deref() {
        Some("false") => super::Purpose::Background,
        _ => super::Purpose::Opening,
    };
    let chosen = param(parts, "copy");
    let pick = chosen.as_deref().map_or(Pick::Reading, Pick::Copy);
    let copy = super::prepare_copy(api, &reader, &book, purpose, pick).await?;
    Ok(ok(&copy))
}

struct Prepared {
    reader: Reader,
    digest: String,
    title: String,
}

async fn prepared_file<S: Services>(api: &Arc<Api<S>>, reader: Reader, edition: &str) -> Result<Prepared, Stop> {
    let opened = checked_edition(api, &reader, edition, false).await?;
    let e = edition.to_owned();
    let (digest, version) = in_edition(api, &reader, move |db, _, _| {
        S::ReadingEdition::source(db, &e)?.ok_or_else(|| Error::from(rusqlite::Error::QueryReturnedNoRows))
    })
    .await?;
    if !S::LibraryOffline::is_digest(&digest) {
        return Err(Stop::Fail(Error::Internal("an edition's digest is malformed")));
    }
    if version == pdf::PDFBOX_TEXT_VERSION {
        return Err(refused("edition_requires_prepare"));
    }
    if !files::is_file(&api.prepare.dirs.original::<S>(&digest)) {
        return Err(refused("edition_requires_prepare"));
    }
    Ok(Prepared {
        reader,
        digest,
        title: opened.title,
    })
}

async fn signed<S: Services>(api: &Arc<Api<S>>, token: Option<Token>, display: bool) -> Result<Reader, Stop> {
    reader(api, token, display).await
}

fn bounded(parts: &Parts, name: &str) -> Result<String, Stop> {
    param(parts, name)
        .filter(|v| !utf16::is_blank(v) && utf16::utf16_len(v) <= 512)
        .ok_or_else(|| Stop::Reply(crate::api::support::failure(&Error::Failure("invalid_markup"))))
}

async fn markup<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let href = bounded(parts, "href")?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let key = format!("{}\n{href}", prepared.digest);
    if let Some(found) = api.prepare.pages.markup(&key) {
        return Ok(json_body(found.as_ref().to_owned()));
    }
    let (state, digest) = (Arc::clone(api), prepared.digest.clone());
    let found = tokio::task::spawn_blocking(move || chapter_markup(&state, &digest, &href))
        .await
        .map_err(super::internal)?
        .map_err(unread)?;
    api.prepare.pages.keep_markup(key, Arc::from(found.as_str()));
    Ok(json_body(found))
}

pub(super) fn readable<S: Services>(api: &Api<S>, digest: &str, kind: Format) -> Result<std::path::PathBuf, Unread> {
    let original = api.prepare.dirs.original::<S>(digest);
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
fn chapter_markup<S: Services>(api: &Api<S>, digest: &str, href: &str) -> Result<String, Unread> {
    markup_reply(&stored_markup(api, digest, href)?)
}

fn stored_markup<S: Services>(api: &Api<S>, digest: &str, href: &str) -> Result<String, Unread> {
    let original = api.prepare.dirs.original::<S>(digest);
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

fn json_body(body: String) -> Response {
    let mut reply = (StatusCode::OK, Body::from(body)).into_response();
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    private(reply.headers_mut());
    reply
}

async fn image<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let entry = bounded(parts, "path")?;
    let width = param(parts, "width").map(|raw| drawn_width(Some(&raw))).transpose()?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let (state, digest) = (Arc::clone(api), prepared.digest.clone());
    let found = tokio::task::spawn_blocking(move || {
        let original = state.prepare.dirs.original::<S>(&digest);
        match format::kept(&original) {
            Ok(kind) => Ok(epub::image(&readable(&state, &digest, kind).map_err(unread)?, &entry)),
            Err(e) => Err(super::internal(e)),
        }
    })
    .await
    .map_err(super::internal)??;
    let (bytes, media) = found.ok_or_else(|| refused("image_not_found"))?;
    let (bytes, media) = match width {
        Some(width) => pages::fitted(api, bytes, media, width).await.map_err(unread)?,
        None => (bytes, media),
    };
    let mut reply = (StatusCode::OK, Body::from(bytes)).into_response();
    private(reply.headers_mut());
    let media = HeaderValue::from_str(&media).map_err(super::internal)?;
    reply.headers_mut().insert(header::CONTENT_TYPE, media);
    Ok(reply)
}

async fn layout<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let reader = signed(api, token, display).await?;
    let prepared = prepared_file(api, reader, &edition).await?;
    let layout = pages::layout(api, &prepared.digest).await.map_err(unread)?;
    Ok(json_body(layout_reply(&layout.json).map_err(unread)?))
}

fn number(raw: Option<&str>) -> Result<i32, Stop> {
    raw.and_then(|r| r.parse::<i32>().ok())
        .ok_or_else(|| refused("invalid_page_request"))
}

fn drawn_width(raw: Option<&str>) -> Result<u32, Stop> {
    u32::try_from(number(raw)?)
        .ok()
        .filter(|w| pdf::PAGE_WIDTHS.contains(w))
        .ok_or_else(|| refused("invalid_page_request"))
}

async fn page_image<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
    page: &str,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let page = number(Some(page))?;
    let width = drawn_width(param(parts, "width").as_deref())?;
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

async fn words<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    edition: String,
    page: &str,
) -> Result<Response, Stop> {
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
            href: layout
                .pages
                .get(at - 1)
                .cloned()
                .ok_or_else(|| refused("page_not_found"))?,
            words: Vec::new(),
        };
        return Ok(json_body(empty.to_json()));
    }
    let found = pages::words(api, &prepared.digest, at).await.map_err(unread)?;
    Ok(json_body(found))
}

pub(in crate::api) struct Original {
    pub(in crate::api) path: std::path::PathBuf,
    pub(in crate::api) digest: String,
    pub(in crate::api) size: u64,
    pdf: bool,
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

    fn file_name(&self) -> String {
        let kept: String = self
            .title
            .as_deref()
            .unwrap_or_default()
            .chars()
            .filter(|c| utf16::is_letter(*c) || utf16::is_number(*c) || " ._'-".contains(*c))
            .collect();
        let mut spaced = String::with_capacity(kept.len());
        for c in kept.chars() {
            let space = matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
            if !space {
                spaced.push(c);
            } else if !spaced.ends_with(' ') {
                spaced.push(' ');
            }
        }
        let cut = utf16::take(utf16::trim(&spaced), 80);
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

pub(in crate::api) async fn original_for<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    edition: &str,
) -> Result<Original, Stop> {
    let (p, e) = (reader.grant.id.clone(), edition.to_owned());
    let borrowed = api
        .db(move |store| {
            store.write(|tx| {
                let work = S::ReadingEdition::series(tx, &e)?;
                Ok(match work {
                    Some(work) => S::LibraryLoans::open(tx, &p, &work, now())?.is_some(),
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
        let (digest, _) =
            S::ReadingEdition::source(db, &e)?.ok_or_else(|| Error::from(rusqlite::Error::QueryReturnedNoRows))?;
        let fields = S::ReadingEdition::fields(db, &e)?;
        let title = fields
            .and_then(|f| serde_json::from_str::<serde_json::Value>(&f).ok())
            .and_then(|v| v.get("title").and_then(serde_json::Value::as_str).map(str::to_owned));
        Ok((digest, title))
    })
    .await?;
    if !S::LibraryOffline::is_digest(&digest) {
        return Err(Stop::Fail(Error::Internal("an edition's digest is malformed")));
    }
    let (state, d) = (Arc::clone(api), digest.clone());
    let checked = tokio::task::spawn_blocking(move || whole(&state, &d))
        .await
        .map_err(super::internal)?;
    let Some((size, kind)) = checked else {
        lock(&api.prepare.verified).retain(|_, v| v.digest != digest);
        return Err(refused("edition_requires_prepare"));
    };
    Ok(Original {
        path: api.prepare.dirs.original::<S>(&digest),
        digest,
        size,
        pdf: kind == Format::Pdf,
        ebook: match kind {
            Format::Ebook(ebook) => Some(ebook),
            Format::Epub | Format::Pdf | Format::Comic(_) | Format::Refused(_) => None,
        },
        comic: match kind {
            Format::Comic(kind) => Some(kind),
            Format::Epub | Format::Pdf | Format::Ebook(_) | Format::Refused(_) => None,
        },
        title,
    })
}

fn whole<S: Services>(api: &Api<S>, digest: &str) -> Option<(u64, Format)> {
    use sha2::Digest as _;
    use std::io::Read as _;
    let path = api.prepare.dirs.original::<S>(digest);
    if !files::is_file(&path) {
        return None;
    }
    let size = std::fs::metadata(&path).ok()?.len();
    if !(1..=wordperch_kavita_api::download::MAX_ORIGINAL_BYTES).contains(&size) {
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
        hasher.update(buffer.get(..read)?);
    }
    if wordperch_content::blocks::hex(&hasher.finalize()) != digest {
        return None;
    }
    Some((size, format::kept(&path).ok()?))
}

async fn content_link<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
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

async fn content<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    library(api).await.map_err(|stop| match stop {
        Stop::Fail(e) => Stop::Reply(crate::api::support::failure(&e)),
        other @ (Stop::Reply(_) | Stop::Library(_)) => other,
    })?;
    let ticket = crate::api::access::ticket(&parts.uri);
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
    let reading = api.prepare.busy.reading();
    Ok(reading.until_sent(super::ranges::reply(parts, &file).await?))
}
