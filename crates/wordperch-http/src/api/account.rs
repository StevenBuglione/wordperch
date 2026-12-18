//! What the server keeps for a reader on every device (Kotlin `library/AccountRoutes.kt`): settings, Your data,
//! statistics and goals, fonts, collections and smart shelves, marks, Up next, the Inbox's seen mark, the AI's read
//! log, and the owner's view of feedback. Each route also has its paired-TV twin under `/api/v2/display/me` where
//! Kotlin has one.
//!
//! Every route refuses in Kotlin's order. Kotlin makes most replies private (`privateResponse()`) before it checks
//! the library and the reader, so those refusals carry the private headers twice; the routes that make their reply
//! private later, or never, refuse with them once. [`Private`] says which a route is.

use std::sync::Arc;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wordperch_accounts::reader::{self, Grant};
use wordperch_accounts::{Error, token_shaped};
use wordperch_domain::kotlin;
use wordperch_library::{fonts, shelves};
use wordperch_reading::{account, feedback, marks, remote, stats};

use super::Api;
use super::support::{cookie, error, failure, failure_after_private, is_json, library_failure, private, private_json};

const DISPLAY_COOKIE: &str = "wordperch-display";
const READER_COOKIE: &str = "wordperch-reader";

/// One account route, by method and path. `display` is the paired-TV twin.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Preferences {
        display: bool,
    },
    ChangePreferences {
        display: bool,
    },
    Data {
        display: bool,
    },
    Stats {
        display: bool,
    },
    SetGoals,
    Fonts {
        display: bool,
    },
    FontFile {
        display: bool,
        id: String,
    },
    AddFont,
    RenameFont(String),
    RemoveFont(String),
    Shelf {
        display: bool,
        id: String,
    },
    CreateShelf,
    OrderShelves,
    UpdateShelf(String),
    RemoveShelf(String),
    ChangeShelfBooks(String),
    OrderShelfBooks(String),
    Marks {
        display: bool,
        id: String,
    },
    UpNext {
        display: bool,
    },
    InboxSeen {
        display: bool,
    },
    AiLog {
        display: bool,
    },
    Feedback,
    MarkFeedback(String),
    ReplyFeedback(String),
    ExportLink,
    Export,
    DeviceNow(String),
    Libraries,
    /// No library takes readers' accounts in production, so the ID decides nothing.
    LinkLibrary,
    UnlinkLibrary(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(id) = local
        .strip_prefix("devices/")
        .and_then(|rest| rest.strip_suffix("/now"))
    {
        return (method == Method::GET).then(|| super::segment(id).map(Route::DeviceNow))?;
    }
    if let Some(id) = local.strip_prefix("admin/feedback/") {
        return match (method, id.strip_suffix("/reply")) {
            (&Method::PATCH, None) => Some(Route::MarkFeedback(super::segment(id)?)),
            (&Method::POST, Some(id)) => Some(Route::ReplyFeedback(super::segment(id)?)),
            _ => None,
        };
    }
    if method == Method::GET && local == "admin/feedback" {
        return Some(Route::Feedback);
    }
    let (display, rest) = match local.strip_prefix("display/me/") {
        Some(rest) => (true, rest),
        None => (false, local.strip_prefix("me/")?),
    };
    let reader = !display;
    Some(match (method, rest) {
        (&Method::GET, "preferences") => Route::Preferences { display },
        (&Method::PUT, "preferences") => Route::ChangePreferences { display },
        (&Method::GET, "data") => Route::Data { display },
        (&Method::GET, "stats") => Route::Stats { display },
        (&Method::PUT, "stats/goals") if reader => Route::SetGoals,
        (&Method::GET, "fonts") => Route::Fonts { display },
        (&Method::POST, "fonts") if reader => Route::AddFont,
        (&Method::POST, "shelves") if reader => Route::CreateShelf,
        (&Method::PUT, "shelves/order") if reader => Route::OrderShelves,
        (&Method::PUT, "up-next") => Route::UpNext { display },
        (&Method::POST, "inbox/seen") => Route::InboxSeen { display },
        (&Method::GET, "ai-log") => Route::AiLog { display },
        (&Method::POST, "export-link") if reader => Route::ExportLink,
        (&Method::GET, "export") if reader => Route::Export,
        (&Method::GET, "libraries") if reader => Route::Libraries,
        (method, rest) => return with_id(method, rest, display),
    })
}

/// The routes with an ID in their path.
fn with_id(method: &Method, rest: &str, display: bool) -> Option<Route> {
    let reader = !display;
    if let Some(id) = rest.strip_prefix("libraries/") {
        let id = super::segment(id)?;
        return match *method {
            Method::PUT if reader => Some(Route::LinkLibrary),
            Method::DELETE if reader => Some(Route::UnlinkLibrary(id)),
            _ => None,
        };
    }
    if let Some(id) = rest.strip_prefix("fonts/") {
        let id = super::segment(id)?;
        return match *method {
            Method::GET => Some(Route::FontFile { display, id }),
            Method::PUT if reader => Some(Route::RenameFont(id)),
            Method::DELETE if reader => Some(Route::RemoveFont(id)),
            _ => None,
        };
    }
    if let Some(path) = rest.strip_prefix("books/") {
        let id = path.strip_suffix("/marks")?;
        return (method == Method::GET).then(|| super::segment(id).map(|id| Route::Marks { display, id }))?;
    }
    let path = rest.strip_prefix("shelves/")?;
    if let Some(id) = path.strip_suffix("/books/order") {
        return (*method == Method::PUT && reader).then(|| super::segment(id).map(Route::OrderShelfBooks))?;
    }
    if let Some(id) = path.strip_suffix("/books") {
        return (*method == Method::POST && reader).then(|| super::segment(id).map(Route::ChangeShelfBooks))?;
    }
    let id = super::segment(path)?;
    match *method {
        Method::GET => Some(Route::Shelf { display, id }),
        Method::PUT if reader => Some(Route::UpdateShelf(id)),
        Method::DELETE if reader => Some(Route::RemoveShelf(id)),
        _ => None,
    }
}

/// A request taken apart, so it can still go to Kotlin whole after Rust read its body.
pub(super) struct Call {
    pub(super) parts: Parts,
    pub(super) body: Body,
}

impl Call {
    pub(super) fn back(self) -> Request {
        Request::from_parts(self.parts, self.body)
    }

    /// Kotlin's `sourceRequest`: JSON only (415), at most `maximum` bytes (413). A body that isn't UTF-8 or doesn't
    /// parse goes to Kotlin, whose JSON reader and its 400 or 500 replies are the reference.
    pub(super) async fn json<T: DeserializeOwned>(&mut self, maximum: usize) -> Result<T, Stop> {
        if !is_json(&self.parts.headers) {
            return Err(Stop::Reply(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_json")));
        }
        let bytes: Bytes = match to_bytes(std::mem::take(&mut self.body), maximum + 1).await {
            Ok(bytes) if bytes.len() <= maximum => bytes,
            _ => return Err(Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large"))),
        };
        self.body = Body::from(bytes.clone());
        let text = std::str::from_utf8(&bytes).map_err(|_| Stop::Forward)?;
        serde_json::from_str(text).map_err(|_| Stop::Forward)
    }
}

/// Kotlin's `trustedMutation`: a trusted `Origin`, or a script's key, which a browser never adds by itself.
pub(super) fn trusted(api: &Api, parts: &Parts) -> bool {
    super::script_keys::carried(parts) || api.trusted(parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()))
}

/// Why a route stopped before its answer.
pub(super) enum Stop {
    /// Kotlin answers: a case Rust leaves to it.
    Forward,
    /// A failure, answered as Kotlin's `StatusPages` would at this point of the route.
    Fail(Error),
    /// A reply already made.
    Reply(Response),
    /// Kotlin's `LibraryFailure` with this code, answered by its own handler.
    Library(&'static str),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Fail(error)
    }
}

/// Whether the route made its reply private before the step that failed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Private {
    Before,
    After,
}

pub(super) fn finish(call: Call, private: Private, result: Result<Response, Stop>) -> Result<Response, Request> {
    match result {
        Ok(reply) | Err(Stop::Reply(reply)) => Ok(reply),
        Err(Stop::Fail(e)) if private == Private::Before => Ok(failure_after_private(&e)),
        Err(Stop::Fail(e)) => Ok(failure(&e)),
        Err(Stop::Library(code)) => {
            let mut reply = library_failure(code);
            if private == Private::Before {
                super::support::private(reply.headers_mut());
            }
            Ok(reply)
        }
        Err(Stop::Forward) => Err(call.back()),
    }
}

/// Kotlin's `active()` then `call.token()`: the library must be served (503 `reader_unavailable`), then a paired TV
/// needs a well-formed display cookie (401). A reader's is `readerToken()`: the script key the request carries (none
/// for the owner's key), else the reader cookie, which may hold a reader's key too (`catalog::reader` reads both).
pub(super) async fn token(api: &Api, parts: &Parts, display: bool) -> Result<Option<String>, Stop> {
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Err(Stop::Fail(Error::Failure("reader_unavailable"))),
        Some(true) => {}
    }
    let headers = &parts.headers;
    if display {
        let token = cookie(headers, DISPLAY_COOKIE).filter(|t| token_shaped(t));
        return token
            .map(|t| Some(t.to_owned()))
            .ok_or(Stop::Fail(Error::Failure("sign_in_required")));
    }
    if let Some(key) = super::script_keys::of(parts) {
        return Ok(key.reader_token());
    }
    Ok(cookie(headers, READER_COOKIE).map(str::to_owned))
}

/// Kotlin's `account(token, display, write) { db, grant -> … }`: the reader (renewing their session), then `block`
/// once they're still signed in the same way.
pub(super) async fn act<T: Send + 'static>(
    api: &Arc<Api>,
    token: Option<String>,
    display: bool,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    Ok(api
        .db(move |store| {
            let now = wordperch_accounts::now();
            let grant = reader::signed_in(store, token.as_deref(), display, now)?;
            reader::account(store, &grant, write, now, |db| block(db, &grant, now))
        })
        .await?)
}

/// Kotlin's `takeIf { it.length in range } ?: throw ReaderFailure(code)` on a path parameter.
pub(super) fn id_in(id: &str, range: std::ops::RangeInclusive<usize>, code: &'static str) -> Result<(), Stop> {
    if range.contains(&kotlin::utf16_len(id)) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure(code)))
    }
}

/// A refusal a route makes before its reply is private, so its headers appear once whatever the route does later.
pub(super) fn early<T>(checked: Result<T, Stop>) -> Result<T, Stop> {
    match checked {
        Err(Stop::Fail(e)) => Err(Stop::Reply(failure(&e))),
        checked => checked,
    }
}

pub(super) fn ok<T: Serialize>(value: &T) -> Response {
    private_json(StatusCode::OK, value)
}

pub(super) fn no_content() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

pub(super) fn untrusted() -> Stop {
    Stop::Reply(error(StatusCode::FORBIDDEN, "untrusted_origin"))
}

/// Answers an account route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Preferences { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| Ok(account::preferences(db, &g.id)?)).await,
        ),
        Route::ChangePreferences { display } => (Private::Before, change_preferences(api, &mut call, display).await),
        Route::Data { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| Ok(account::data(db, &g.id)?)).await,
        ),
        Route::Stats { display } => (Private::Before, reading_stats(api, &call.parts, display).await),
        Route::SetGoals => (Private::Before, set_goals(api, &mut call).await),
        Route::Fonts { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| Ok(fonts::list(db, &g.id)?)).await,
        ),
        Route::FontFile { display, id } => (Private::After, font_file(api, &call.parts, display, id).await),
        Route::AddFont => (Private::Before, add_font(api, &mut call).await),
        Route::RenameFont(id) => (Private::Before, rename_font(api, &mut call, id).await),
        Route::RemoveFont(id) => (Private::After, remove_font(api, &call.parts, id).await),
        Route::Shelf { display, id } => (Private::Before, shelf(api, &call.parts, display, id).await),
        Route::Marks { display, id } => (Private::Before, book_marks(api, &call.parts, display, id).await),
        Route::UpNext { display } => (Private::After, up_next(api, &mut call, display).await),
        Route::InboxSeen { display } => (Private::After, inbox_seen(api, &call.parts, display).await),
        Route::AiLog { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| Ok(account::ai_log(db, &g.id)?)).await,
        ),
        Route::Feedback => (Private::Before, feedback_list(api, &call.parts).await),
        Route::MarkFeedback(id) => (Private::After, mark_feedback(api, &mut call, id).await),
        Route::ReplyFeedback(id) => (Private::After, reply_feedback(api, &mut call, id).await),
        Route::CreateShelf => (Private::Before, create_shelf(api, &mut call).await),
        Route::OrderShelves => (Private::After, order_shelves(api, &mut call).await),
        Route::UpdateShelf(id) => (Private::Before, update_shelf(api, &mut call, id).await),
        Route::RemoveShelf(id) => (Private::After, remove_shelf(api, &call.parts, id).await),
        Route::ChangeShelfBooks(id) => (Private::Before, change_shelf_books(api, &mut call, id).await),
        Route::OrderShelfBooks(id) => (Private::After, order_shelf_books(api, &mut call, id).await),
        Route::ExportLink => super::export::link(api, &mut call).await,
        Route::Export => super::export::download(api, &mut call).await,
        Route::DeviceNow(id) => (Private::After, device_now(api, &call.parts, id).await),
        Route::Libraries => (Private::After, library_accounts(api, &call.parts).await),
        Route::LinkLibrary => (Private::After, link_library(api, &mut call).await),
        Route::UnlinkLibrary(key) => (Private::After, unlink_library(api, &call.parts, key).await),
    };
    finish(call, private, result)
}

/// A route that makes its reply private, then reads one thing for the reader.
async fn read<T: Serialize + Send + 'static>(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    block: impl FnOnce(&Connection, &Grant) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let value = act(api, token, display, false, move |db, g, _| block(db, g)).await?;
    Ok(ok(&value))
}

async fn change_preferences(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: account::Change = call.json(8_000).await?;
    let token = token(api, &call.parts, display).await?;
    let values = change.values.0;
    let changed = act(api, token, display, true, move |db, g, now| {
        account::change(db, &g.id, &values, now)
    })
    .await?;
    Ok(ok(&changed))
}

/// Statistics in the reader's zone. A zone named by region is left to Kotlin and its time-zone database.
async fn reading_stats(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let zone = super::support::query(&parts.uri, "zone");
    // Ktor decodes a query its own way; one Rust can't decode goes to Kotlin.
    if zone.is_none() && parts.uri.query().is_some_and(|q| q.contains('%')) {
        return Err(Stop::Forward);
    }
    let (zone, offset) = match wordperch_domain::java::zone(zone.as_deref()) {
        wordperch_domain::java::Zone::Fixed { id, offset } => (id, offset),
        wordperch_domain::java::Zone::Region => return Err(Stop::Forward),
    };
    let token = token(api, parts, display).await?;
    let now_millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let stats = act(api, token, display, false, move |db, g, _| {
        stats::stats(db, &g.id, &zone, offset, now_millis)
    })
    .await?;
    Ok(ok(&stats))
}

async fn set_goals(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: stats::GoalsChange = call.json(1_000).await?;
    let token = token(api, &call.parts, false).await?;
    let goals = act(api, token, false, true, move |db, g, now| {
        stats::set_goals(db, &g.id, &change, now)
    })
    .await?;
    Ok(ok(&goals))
}

/// A font file: refusals carry the private headers once, as Kotlin makes the reply private only once it has the file.
async fn font_file(api: &Arc<Api>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    id_in(&id, 8..=64, "font_not_found")?;
    let token = token(api, parts, display).await?;
    let (bytes, sha) = act(api, token, display, false, move |db, g, _| fonts::data(db, &g.id, &id)).await?;
    let kind = if bytes.len() >= 4 && bytes[0] == b'O' {
        "font/otf"
    } else {
        "font/ttf"
    };
    let mut reply = Body::from(bytes).into_response();
    let headers = reply.headers_mut();
    private(headers);
    if let Ok(etag) = HeaderValue::from_str(&format!("\"{sha}\"")) {
        headers.insert(header::ETAG, etag);
    }
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    Ok(reply)
}

/// Adds a font file (Kotlin `addFont`). Whatever Rust answers, the rest of the upload is read and dropped first, so
/// a client still sending it gets the answer, as Ktor lets it.
async fn add_font(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let result = add_checked_font(api, call).await;
    if !matches!(result, Err(Stop::Forward)) {
        drain(std::mem::take(&mut call.body), DRAIN).await;
    }
    result
}

/// The size is refused before the reply is private, from `Content-Length` and then from the bytes. The reader must
/// be signed in before the file is checked, and still be when it is kept.
async fn add_checked_font(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let too_large = || Stop::Reply(failure(&Error::Failure("font_too_large")));
    let limit = wordperch_content::fonts::MAX_UPLOAD;
    let length = call
        .parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok());
    if length
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|n| n > limit as u64)
    {
        return Err(too_large());
    }
    let bytes = upload(std::mem::take(&mut call.body), limit)
        .await
        .ok_or_else(too_large)?;
    call.body = Body::from(bytes.clone());
    let name = font_name(&call.parts)?;
    let token = token(api, &call.parts, false).await?;
    let now = wordperch_accounts::now();
    let signed_in = token.clone();
    api.db(move |store| reader::signed_in(store, signed_in.as_deref(), false, now))
        .await?;
    let checked = tokio::task::spawn_blocking(move || wordperch_content::fonts::check(&bytes))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the font check failed")))?
        .map_err(|refused| Stop::Fail(Error::Failure(refused.code())))?;
    let font = act(api, token, false, true, move |db, g, now| {
        fonts::add(db, &g.id, &name, &checked, now)
    })
    .await?;
    Ok(ok(&font))
}

/// The most of a refused upload read and dropped, so a client still sending it gets the refusal, as Ktor does.
/// Past this the connection closes instead.
const DRAIN: usize = 64 * 1024 * 1024;

/// The body, or `None` past `limit` bytes (with the rest read and dropped) or when the client stops sending.
async fn upload(mut body: Body, limit: usize) -> Option<Bytes> {
    use http_body_util::BodyExt as _;
    let mut bytes = Vec::new();
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.ok()?.into_data() else {
            continue;
        };
        if bytes.len() + data.len() > limit {
            drain(body, DRAIN.saturating_sub(bytes.len() + data.len())).await;
            return None;
        }
        bytes.extend_from_slice(&data);
    }
    Some(Bytes::from(bytes))
}

/// Reads and drops at most `left` more bytes of `body`.
async fn drain(mut body: Body, mut left: usize) {
    use http_body_util::BodyExt as _;
    while let Some(Ok(frame)) = body.frame().await {
        let read = frame.data_ref().map_or(0, Bytes::len);
        if read >= left {
            return;
        }
        left -= read;
    }
}

/// The `name` query parameter as Ktor reads it, or `Forward` for a query Ktor would refuse or decode its own way: a
/// malformed escape, bytes that aren't UTF-8, or more than the 1,000 parameters Ktor reads.
fn font_name(parts: &Parts) -> Result<String, Stop> {
    let Some(query) = parts.uri.query() else {
        return Ok(String::new());
    };
    let bytes = query.as_bytes();
    let malformed = bytes.iter().enumerate().any(|(at, &b)| {
        b == b'%'
            && !bytes
                .get(at + 1..at + 3)
                .is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit))
    });
    if malformed
        || query.split('&').count() > 1_000
        || percent_encoding::percent_decode_str(query).decode_utf8().is_err()
    {
        return Err(Stop::Forward);
    }
    Ok(super::support::query(&parts.uri, "name").map_or_else(String::new, std::borrow::Cow::into_owned))
}

async fn rename_font(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    // Kotlin checks the ID before it reads the body, so this refusal comes before the reply is private.
    early(id_in(&id, 8..=64, "font_not_found"))?;
    let change: fonts::Rename = call.json(1_000).await?;
    let token = token(api, &call.parts, false).await?;
    if !change.valid() {
        return Err(Stop::Fail(Error::Failure("invalid_font_name")));
    }
    let listed = act(api, token, false, true, move |db, g, _| {
        fonts::rename(db, &g.id, &id, &change.family)
    })
    .await?;
    Ok(ok(&listed))
}

async fn remove_font(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&id, 8..=64, "font_not_found")?;
    let token = token(api, parts, false).await?;
    act(api, token, false, true, move |db, g, _| fonts::remove(db, &g.id, &id)).await?;
    Ok(no_content())
}

/// One shelf; the ID is checked before the reply is private.
async fn shelf(api: &Arc<Api>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    shelf_id(&id)?;
    let token = token(api, parts, display).await?;
    let shelf = act(api, token, display, false, move |db, g, _| {
        let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
        shelves::get(db, &g.id, &connection, &id)
    })
    .await?;
    Ok(ok(&shelf))
}

async fn book_marks(api: &Arc<Api>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    early(id_in(&id, 1..=64, "book_not_found"))?;
    let token = token(api, parts, display).await?;
    let marks = act(api, token, display, false, move |db, g, _| {
        Ok(marks::marks(db, &g.id, &id)?)
    })
    .await?;
    Ok(ok(&marks))
}

async fn up_next(api: &Arc<Api>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let order: marks::UpNextOrder = call.json(8_000).await?;
    let token = token(api, &call.parts, display).await?;
    if !order.valid() {
        return Err(Stop::Fail(Error::Failure("invalid_preferences")));
    }
    act(api, token, display, true, move |db, g, now| {
        Ok(marks::reorder_up_next(db, &g.id, &order.books, now)?)
    })
    .await?;
    Ok(no_content())
}

async fn inbox_seen(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, display).await?;
    act(api, token, display, true, move |db, g, now| {
        Ok(wordperch_library::inbox::seen(db, &g.id, now)?)
    })
    .await?;
    Ok(no_content())
}

/// What one of the reader's TVs shows, for the phone's remote. Kotlin checks the TV's ID after the library and before
/// the reader (`displayId()` is an argument of the call), and makes the reply private only once it has it.
async fn device_now(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    if !remote::is_uuid(&id) {
        return Err(Stop::Fail(Error::Failure("invalid_display_request")));
    }
    let now = act(api, token, false, false, move |db, g, now| {
        remote::now(db, &g.id, &id, now)
    })
    .await?;
    Ok(ok(&now))
}

/// The other libraries whose readers link their own accounts (Kotlin `libraryAccounts`): none is served in production,
/// so the list is empty once the reader is signed in.
async fn library_accounts(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    api.db(move |store| reader::signed_in(store, token.as_deref(), false, wordperch_accounts::now()))
        .await?;
    Ok(ok(&serde_json::json!({ "libraries": [] })))
}

/// Kotlin's `CredentialInput`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    secret: String,
    #[serde(default)]
    #[expect(
        dead_code,
        reason = "parsed for Kotlin's refusals; no library takes a link in production"
    )]
    label: Option<String>,
}

/// Linking an account on another library: the secret is checked, then the reader, then the library, which is never
/// one that takes readers' accounts in production (404).
async fn link_library(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: Credential = call.json(8_192 + 512).await?;
    if kotlin::utf16_len(kotlin::trim(&input.secret)) < 8 {
        return Err(Stop::Fail(Error::Failure("invalid_credential")));
    }
    let token = token(api, &call.parts, false).await?;
    api.db(move |store| reader::signed_in(store, token.as_deref(), false, wordperch_accounts::now()))
        .await?;
    Err(Stop::Fail(Error::Failure("library_not_found")))
}

/// Unlinking: the reader's row and the key in their vault go, whether or not the library is still served.
async fn unlink_library(api: &Arc<Api>, parts: &Parts, key: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    api.db(move |store| {
        let now = wordperch_accounts::now();
        let grant = reader::signed_in(store, token.as_deref(), false, now)?;
        store.write(|tx| wordperch_library::members::unlink_account(tx, &grant.id, &key, now))
    })
    .await?;
    Ok(ok(&serde_json::json!({ "libraries": [] })))
}

/// A shelf's ID, checked before anything is read: a refusal here is never private twice.
fn shelf_id(id: &str) -> Result<(), Stop> {
    early(id_in(id, 8..=64, "shelf_not_found"))
}

async fn create_shelf(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: shelves::Input = call.json(20_000).await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        shelves::create(db, &g.id, &input, now)
    })
    .await?;
    Ok(ok(&shelf))
}

async fn order_shelves(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let order: shelves::Order = call.json(20_000).await?;
    let token = token(api, &call.parts, false).await?;
    act(api, token, false, true, move |db, g, _| {
        shelves::order(db, &g.id, &order)
    })
    .await?;
    Ok(no_content())
}

async fn update_shelf(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let input: shelves::Input = call.json(20_000).await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        shelves::update(db, &g.id, &id, &input, now)
    })
    .await?;
    Ok(ok(&shelf))
}

async fn remove_shelf(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let token = token(api, parts, false).await?;
    act(api, token, false, true, move |db, g, _| shelves::remove(db, &g.id, &id)).await?;
    Ok(no_content())
}

async fn change_shelf_books(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let change: shelves::BooksChange = call.json(200_000).await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        shelves::change_books(db, &g.id, &id, &change, now)
    })
    .await?;
    Ok(ok(&shelf))
}

async fn order_shelf_books(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let order: shelves::Order = call.json(1_100_000).await?;
    let token = token(api, &call.parts, false).await?;
    act(api, token, false, true, move |db, g, now| {
        shelves::order_books(db, &g.id, &id, &order, now)
    })
    .await?;
    Ok(no_content())
}

/// Kotlin's `owner(ctx)`: the owner's script key, else the owner's session from the `wordperch-owner` cookie, else
/// 403 `owner_required`.
pub(super) async fn owner(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if super::script_keys::owner_key(parts) {
        return Ok(());
    }
    owner_session(api, parts).await
}

/// The owner's session from the `wordperch-owner` cookie alone (`store.ownerForSession`), else 403
/// `owner_required`: the routes that read the cookie themselves, which the owner's key doesn't open.
pub(super) async fn owner_session(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    let token = cookie(&parts.headers, super::keys::OWNER_COOKIE).map(str::to_owned);
    super::keys::owner_session(api, token).await.map_err(Stop::Reply)
}

/// Kotlin's `active()` for the owner's routes.
pub(super) async fn library(api: &Api) -> Result<(), Stop> {
    match api.library_served().await {
        None => Err(Stop::Forward),
        Some(false) => Err(Stop::Fail(Error::Failure("reader_unavailable"))),
        Some(true) => Ok(()),
    }
}

async fn feedback_list(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    // `owner(ctx)` refuses with a reply of its own, before the route makes its reply private.
    owner(api, parts).await?;
    library(api).await?;
    let list = api.db(|store| store.read(|db| Ok(feedback::list(db)?))).await?;
    Ok(ok(&list))
}

/// Kotlin's `sourceOwner`, then the feedback's ID (36 characters, else 404).
async fn source_owner(api: &Arc<Api>, parts: &Parts, id: &str) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await?;
    id_in(id, 36..=36, "feedback_not_found")
}

async fn mark_feedback(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let change: feedback::Change = call.json(2_048).await?;
    library(api).await?;
    api.db(move |store| store.write(|tx| feedback::mark(tx, &id, &change.state, wordperch_accounts::now())))
        .await?;
    Ok(no_content())
}

async fn reply_feedback(api: &Arc<Api>, call: &mut Call, id: String) -> Result<Response, Stop> {
    source_owner(api, &call.parts, &id).await?;
    let reply: feedback::Reply = call.json(2_048).await?;
    library(api).await?;
    api.db(move |store| {
        store.write(|tx| feedback::reply(tx, &id, &reply.body, reply.up_to_chapter, wordperch_accounts::now()))
    })
    .await?;
    Ok(no_content())
}
