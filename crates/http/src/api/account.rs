mod feedback_routes;
mod font_routes;
mod library_routes;
mod shelf_routes;

use std::sync::Arc;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::devices::Devices as _;
use wordperch_accounts_api::local::Local as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::inbox::Inbox as _;
use wordperch_reading_api::account::Account as _;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::remote::Remote as _;
use wordperch_reading_api::stats::StatsCalls as _;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wordperch_accounts_api::reader::Grant;

use wordperch_core::utf16;
use wordperch_reading_api::{account, marks, stats};
use wordperch_store::Error;

use super::Api;
use super::changes;
use super::key_limit;
use super::support::{cookie, error, failure, failure_after_private, is_json, library_failure, private_json};
use crate::Services;
use crate::api::access::Token;
pub(super) use font_routes::{DRAIN, drain, upload};

const DISPLAY_COOKIE: &str = "wordperch-display";
const READER_COOKIE: &str = "wordperch-reader";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Personal(super::reader_data::Route),
    Mine(Mine),
    Fonts(font_routes::Route),
    Shelves(shelf_routes::Route),
    Feedback(feedback_routes::Route),
    ExportLink,
    Export,
    Libraries(library_routes::Route),
}

#[derive(Debug, Clone)]
pub(super) enum Mine {
    Preferences { display: bool },
    ChangePreferences { display: bool },
    Data { display: bool },
    Stats { display: bool },
    SetGoals,
    Marks { display: bool, id: String },
    UpNext { display: bool },
    InboxSeen { display: bool },
    AiLog { display: bool },
    DeviceNow(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(route) = super::reader_data::route(method, local) {
        return Some(Route::Personal(route));
    }
    if let Some(id) = local
        .strip_prefix("devices/")
        .and_then(|rest| rest.strip_suffix("/now"))
    {
        return (method == Method::GET).then(|| super::segment(id).map(|id| Route::Mine(Mine::DeviceNow(id))))?;
    }
    if let Some(id) = local.strip_prefix("admin/feedback/") {
        return match (method, id.strip_suffix("/reply")) {
            (&Method::PATCH, None) => Some(Route::Feedback(feedback_routes::Route::Mark(super::segment(id)?))),
            (&Method::POST, Some(id)) => Some(Route::Feedback(feedback_routes::Route::Reply(super::segment(id)?))),
            _ => None,
        };
    }
    if method == Method::GET && local == "admin/feedback" {
        return Some(Route::Feedback(feedback_routes::Route::List));
    }
    let (display, rest) = match local.strip_prefix("display/me/") {
        Some(rest) => (true, rest),
        None => (false, local.strip_prefix("me/")?),
    };
    let reader = !display;
    Some(match (method, rest) {
        (&Method::GET, "preferences") => Route::Mine(Mine::Preferences { display }),
        (&Method::PUT, "preferences") => Route::Mine(Mine::ChangePreferences { display }),
        (&Method::GET, "data") => Route::Mine(Mine::Data { display }),
        (&Method::GET, "stats") => Route::Mine(Mine::Stats { display }),
        (&Method::PUT, "stats/goals") if reader => Route::Mine(Mine::SetGoals),
        (&Method::GET, "fonts") => Route::Fonts(font_routes::Route::List { display }),
        (&Method::POST, "fonts") if reader => Route::Fonts(font_routes::Route::Add),
        (&Method::POST, "shelves") if reader => Route::Shelves(shelf_routes::Route::Create),
        (&Method::PUT, "shelves/order") if reader => Route::Shelves(shelf_routes::Route::Order),
        (&Method::PUT, "up-next") => Route::Mine(Mine::UpNext { display }),
        (&Method::POST, "inbox/seen") => Route::Mine(Mine::InboxSeen { display }),
        (&Method::GET, "ai-log") => Route::Mine(Mine::AiLog { display }),
        (&Method::POST, "export-link") if reader => Route::ExportLink,
        (&Method::GET, "export") if reader => Route::Export,
        (&Method::GET, "libraries") if reader => Route::Libraries(library_routes::Route::List),
        (method, rest) => return with_id(method, rest, display),
    })
}

fn with_id(method: &Method, rest: &str, display: bool) -> Option<Route> {
    let reader = !display;
    if let Some(id) = rest.strip_prefix("libraries/") {
        let id = super::segment(id)?;
        return match *method {
            Method::PUT if reader => Some(Route::Libraries(library_routes::Route::Link(id))),
            Method::DELETE if reader => Some(Route::Libraries(library_routes::Route::Unlink(id))),
            _ => None,
        };
    }
    if let Some(id) = rest.strip_prefix("fonts/") {
        let id = super::segment(id)?;
        return match *method {
            Method::GET => Some(Route::Fonts(font_routes::Route::File { display, id })),
            Method::PUT if reader => Some(Route::Fonts(font_routes::Route::Rename(id))),
            Method::DELETE if reader => Some(Route::Fonts(font_routes::Route::Remove(id))),
            _ => None,
        };
    }
    if let Some(path) = rest.strip_prefix("books/") {
        let id = path.strip_suffix("/marks")?;
        return (method == Method::GET)
            .then(|| super::segment(id).map(|id| Route::Mine(Mine::Marks { display, id })))?;
    }
    let path = rest.strip_prefix("shelves/")?;
    if let Some(id) = path.strip_suffix("/books/order") {
        return (*method == Method::PUT && reader)
            .then(|| super::segment(id).map(|id| Route::Shelves(shelf_routes::Route::OrderBooks(id))))?;
    }
    if let Some(id) = path.strip_suffix("/books") {
        return (*method == Method::POST)
            .then(|| super::segment(id).map(|id| Route::Shelves(shelf_routes::Route::ChangeBooks { display, id })))?;
    }
    let id = super::segment(path)?;
    match *method {
        Method::GET => Some(Route::Shelves(shelf_routes::Route::Get { display, id })),
        Method::PUT if reader => Some(Route::Shelves(shelf_routes::Route::Update(id))),
        Method::DELETE if reader => Some(Route::Shelves(shelf_routes::Route::Remove(id))),
        _ => None,
    }
}

pub(super) struct Call {
    pub(super) parts: Parts,
    pub(super) body: Body,
}

impl Call {
    pub(super) fn back(self) -> Request {
        Request::from_parts(self.parts, self.body)
    }

    pub(super) async fn json<T: DeserializeOwned>(&mut self, maximum: usize, code: &str) -> Result<T, Stop> {
        if !is_json(&self.parts.headers) {
            return Err(Stop::Reply(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_json")));
        }
        let bytes: Bytes = match to_bytes(std::mem::take(&mut self.body), maximum + 1).await {
            Ok(bytes) if bytes.len() <= maximum => bytes,
            _ => return Err(Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large"))),
        };
        self.body = Body::from(bytes.clone());
        let text = super::support::text(&bytes).map_err(Stop::Reply)?;
        wordperch_core::json::from_str(text).map_err(|_| Stop::Reply(error(StatusCode::BAD_REQUEST, code)))
    }
}

pub(super) fn trusted<S: Services>(api: &Api<S>, parts: &Parts) -> bool {
    super::script_keys::carried(parts) || api.trusted(parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()))
}

pub(super) enum Stop {
    Fail(Error),
    Reply(Response),
    Library(&'static str),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Fail(error)
    }
}

impl From<wordperch_core::db::Internal> for Stop {
    fn from(internal: wordperch_core::db::Internal) -> Self {
        Self::Fail(internal.into())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Private {
    Before,
    After,
}

pub(super) fn finish(private: Private, result: Result<Response, Stop>) -> Response {
    match result {
        Ok(reply) | Err(Stop::Reply(reply)) => reply,
        Err(Stop::Fail(e)) if private == Private::Before => failure_after_private(&e),
        Err(Stop::Fail(e)) => failure(&e),
        Err(Stop::Library(code)) => {
            let mut reply = library_failure(code);
            if private == Private::Before {
                super::support::private(reply.headers_mut());
            }
            reply
        }
    }
}

pub(super) async fn token<S: Services>(api: &Api<S>, parts: &Parts, display: bool) -> Result<Option<Token>, Stop> {
    if !api.serves_books().await {
        return Err(Stop::Fail(Error::Failure("reader_unavailable")));
    }
    let headers = &parts.headers;
    if display {
        let token = cookie(headers, DISPLAY_COOKIE).filter(|t| S::Accounts::token_shaped(t));
        return token
            .map(|t| Some(Token::of(parts, t.to_owned())))
            .ok_or(Stop::Fail(Error::Failure("sign_in_required")));
    }
    if let Some(key) = super::script_keys::of(parts) {
        return Ok(key.reader_token().map(|t| Token::of(parts, t)));
    }
    Ok(cookie(headers, READER_COOKIE).map(|t| Token::of(parts, t.to_owned())))
}

pub(super) fn reader_session<S: Services>(parts: &Parts) -> Option<String> {
    if super::script_keys::of(parts).is_some() {
        return None;
    }
    cookie(&parts.headers, READER_COOKIE)
        .filter(|t| S::Accounts::token_shaped(t))
        .map(str::to_owned)
}

pub(super) async fn personal<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let session = reader_session::<S>(parts);
    if display || session.is_none() {
        let token = token(api, parts, display).await?;
        return act(api, token, display, write, block).await;
    }
    Ok(api
        .db(move |store| {
            let perform = |db: &Connection| {
                let now = wordperch_store::now();
                let grant = S::AccountsLocal::profile(db, session.as_deref(), now)?;
                block(db, &grant, now)
            };
            if write {
                store.write(|tx| perform(tx))
            } else {
                store.read(perform)
            }
        })
        .await?)
}

pub(super) async fn act<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (grant, done) = api
        .db(move |store| {
            let now = wordperch_store::now();
            if !write {
                let read = |db: &Connection, grant: &Grant, _: String| block(db, grant, now);
                return S::AccountsReader::reading(store, token.as_deref(), display, now, read);
            }
            let grant = S::AccountsReader::signed_in(store, token.as_deref(), display, now)?;
            let done = S::AccountsReader::account(store, &grant, write, now, |db| block(db, &grant, now))?;
            Ok((grant, done))
        })
        .await?;
    changes::by(&grant.id);
    Ok(done)
}

pub(super) fn id_in(id: &str, range: std::ops::RangeInclusive<usize>, code: &'static str) -> Result<(), Stop> {
    if range.contains(&utf16::utf16_len(id)) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure(code)))
    }
}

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

pub(super) fn misrouted() -> Stop {
    Stop::Fail(Error::Internal("the request reached a handler that doesn't take it"))
}

pub(super) fn untrusted() -> Stop {
    Stop::Reply(error(StatusCode::FORBIDDEN, "untrusted_origin"))
}

pub(super) fn sent_from_here<S: Services>(api: &Api<S>, parts: &Parts) -> Result<(), Stop> {
    if trusted(api, parts) { Ok(()) } else { Err(untrusted()) }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Personal(route) => return super::reader_data::serve(api, call.back(), route).await,
        Route::Fonts(route) => font_routes::serve(api, &mut call, route).await,
        Route::Shelves(route) => shelf_routes::serve(api, &mut call, route).await,
        Route::Feedback(route) => feedback_routes::serve(api, &mut call, route).await,
        Route::Libraries(route) => library_routes::serve(api, &mut call, route).await,
        Route::ExportLink => super::export::link(api, &mut call).await,
        Route::Export => super::export::download(api, &mut call).await,
        Route::Mine(route) => mine(api, &mut call, route).await,
    };
    Ok(finish(private, result))
}

async fn mine<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Mine) -> (Private, Result<Response, Stop>) {
    match route {
        Mine::Preferences { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| {
                Ok(S::ReadingAccount::preferences(db, &g.id)?)
            })
            .await,
        ),
        Mine::ChangePreferences { display } => (Private::Before, change_preferences(api, call, display).await),
        Mine::Data { display } => (
            Private::Before,
            read(api, &call.parts, display, |db, g| {
                Ok(S::ReadingAccount::data(db, &g.id)?)
            })
            .await,
        ),
        Mine::Stats { display } => (Private::Before, reading_stats(api, &call.parts, display).await),
        Mine::SetGoals => (Private::Before, set_goals(api, call).await),
        Mine::Marks { display, id } => (Private::Before, book_marks(api, &call.parts, display, id).await),
        Mine::UpNext { display } => (Private::After, up_next(api, call, display).await),
        Mine::InboxSeen { display } => (Private::After, inbox_seen(api, &call.parts, display).await),
        Mine::AiLog { display } => (Private::Before, {
            let language = super::support::language(&call.parts);
            read(api, &call.parts, display, move |db, g| {
                Ok(S::ReadingAccount::ai_log(db, &g.id, language)?)
            })
            .await
        }),
        Mine::DeviceNow(id) => (Private::After, device_now(api, &call.parts, id).await),
    }
}

async fn read<S: Services, T: Serialize + Send + 'static>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    block: impl FnOnce(&Connection, &Grant) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<Response, Stop> {
    let value = personal(api, parts, display, false, move |db, g, _| block(db, g)).await?;
    Ok(ok(&value))
}

async fn change_preferences<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: account::Change = call.json(8_000, "invalid_preferences").await?;
    let values = change.values.0;
    let changed = personal(api, &call.parts, display, true, move |db, g, now| {
        S::ReadingAccount::change(db, &g.id, &values, now)
    })
    .await?;
    Ok(ok(&changed))
}

async fn reading_stats<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let zone = super::support::query(&parts.uri, "zone");
    let zone = wordperch_core::java::zone(zone.as_deref());
    let token = token(api, parts, display).await?;
    let now_millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let language = super::support::language(parts);
    let limit = key_limit::of_request(api, parts).await?;
    let stats = act(api, token, display, false, move |db, g, _| {
        let mut stats = S::ReadingStats::stats(db, &g.id, &zone, now_millis)?;
        let books: Vec<String> = stats.books.iter().map(|book| book.book_id.clone()).collect();
        if let Some(kept) = limit.among::<S>(db, &books)? {
            stats.books.retain(|book| kept.contains(&book.book_id));
        }
        for gone in S::LibraryCopies::gone(db, &g.id)? {
            if let Some(book) = stats.books.iter_mut().find(|book| book.book_id == gone.book) {
                book.title = gone.title;
            }
        }
        for book in &mut stats.books {
            book.title = wordperch_core::gone::said(std::mem::take(&mut book.title), language);
        }
        Ok(stats)
    })
    .await?;
    Ok(ok(&stats))
}

async fn set_goals<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: stats::GoalsChange = call.json(1_000, "invalid_goals").await?;
    let token = token(api, &call.parts, false).await?;
    let goals = act(api, token, false, true, move |db, g, now| {
        S::ReadingStats::set_goals(db, &g.id, &change, now)
    })
    .await?;
    Ok(ok(&goals))
}

async fn book_marks<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    early(id_in(&id, 1..=64, "book_not_found"))?;
    let token = token(api, parts, display).await?;
    let marks = act(api, token, display, false, move |db, g, _| {
        Ok(S::ReadingMarks::marks(db, &g.id, &id)?)
    })
    .await?;
    Ok(ok(&marks))
}

async fn up_next<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let order: marks::UpNextOrder = call.json(8_000, "invalid_preferences").await?;
    let token = token(api, &call.parts, display).await?;
    if !order.valid() {
        return Err(Stop::Fail(Error::Failure("invalid_preferences")));
    }
    act(api, token, display, true, move |db, g, now| {
        Ok(S::ReadingMarks::reorder_up_next(db, &g.id, &order.books, now)?)
    })
    .await?;
    Ok(no_content())
}

async fn inbox_seen<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let token = token(api, parts, display).await?;
    act(api, token, display, true, move |db, g, now| {
        let device = S::AccountsDevices::id_of(db, &g.digest)?;
        Ok(S::LibraryInbox::seen(db, &g.id, device.as_deref(), now)?)
    })
    .await?;
    Ok(no_content())
}

async fn device_now<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    if !S::ReadingRemote::is_uuid(&id) {
        return Err(Stop::Fail(Error::Failure("invalid_display_request")));
    }
    let now = act(api, token, false, false, move |db, g, now| {
        S::ReadingRemote::now(db, &g.id, &id, now)
    })
    .await?;
    Ok(ok(&now))
}

pub(super) async fn library<S: Services>(api: &Api<S>) -> Result<(), Stop> {
    if api.serves_books().await {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure("reader_unavailable")))
    }
}

#[cfg(test)]
mod tests;
