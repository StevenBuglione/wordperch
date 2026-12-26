mod held;
pub(super) mod live;
mod near;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
mod turn;

use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_reading_api::display::Display as _;
use wordperch_reading_api::remote::Remote as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use wordperch_core::utf16;
use wordperch_crypto::tokens::verifier;
use wordperch_reading_api::display::{Attachment, Command, Owner, Reading, Share};
use wordperch_reading_api::remote;
use wordperch_reading_api::remote::Report;
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition, with_book};
use super::catalog::{Reader, reader};
use super::reading::private_no_content;
use super::support::private;
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Share(String),
    Move(String),
    Reading,
    Report,
    Request(String),
    State,
    Left,
    Commands,
    Near,
    Screens,
    Take,
    Leave,
    Answer(String),
    AskFirst(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "display/reading") => return Some(Route::Reading),
        (&Method::PUT, "display/now") => return Some(Route::Report),
        (&Method::PUT, "display/state") => return Some(Route::State),
        (&Method::DELETE, "display/state") => return Some(Route::Left),
        (&Method::GET, "display/commands") => return Some(Route::Commands),
        (&Method::GET, "display/phone") => return Some(Route::Near),
        (&Method::GET, "devices/now") => return Some(Route::Screens),
        (&Method::POST, "display/turn") => return Some(Route::Take),
        (&Method::DELETE, "display/turn") => return Some(Route::Leave),
        _ => {}
    }
    if let Some(device) = local.strip_prefix("devices/").and_then(|d| d.strip_suffix("/commands")) {
        return (method == Method::POST).then(|| super::segment(device).map(Route::Request))?;
    }
    if method == Method::PUT
        && let Some((device, asked)) = local.strip_prefix("devices/").and_then(|rest| rest.split_once('/'))
    {
        let device = super::segment(device)?;
        return match asked {
            "turn" => Some(Route::Answer(device)),
            "ask-first" => Some(Route::AskFirst(device)),
            _ => None,
        };
    }
    let edition = super::segment(local.strip_prefix("editions/")?.strip_suffix("/display")?)?;
    match *method {
        Method::POST => Some(Route::Share(edition)),
        Method::PUT => Some(Route::Move(edition)),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Share(edition) => (Private::After, share(api, &mut call, edition).await),
        Route::Move(edition) => (Private::After, move_word(api, &mut call, edition).await),
        Route::Reading => (Private::After, reading(api, &call.parts).await),
        Route::Report => (Private::Before, report(api, &mut call).await),
        Route::Request(device) => (Private::After, ask(api, &mut call, device).await),
        Route::State => (Private::Before, held::state(api, &mut call).await),
        Route::Left => (Private::Before, held::left(api, &call.parts).await),
        Route::Commands => (Private::Before, held::commands(api, &call.parts).await),
        Route::Near => (Private::Before, held::near(api, &call.parts).await),
        Route::Screens => (Private::Before, held::devices(api, &call.parts).await),
        Route::Take => (Private::Before, turn::take(api, &call.parts).await),
        Route::Leave => (Private::Before, turn::leave(api, &call.parts).await),
        Route::Answer(device) => (Private::Before, turn::answer(api, &mut call, device).await),
        Route::AskFirst(device) => (Private::Before, turn::ask_first(api, &mut call, device).await),
    };
    Ok(finish(private, result))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ShareBody {
    device_id: String,
    href: String,
    offset: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MoveBody {
    device_id: String,
    epoch: String,
    revision: i32,
    operation_id: String,
    href: String,
    offset: i32,
}

pub(super) fn href_fits(href: &str) -> bool {
    (1..=1024).contains(&utf16::utf16_len(href))
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_display_request"))
}

async fn share<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: ShareBody = call.json(2048, "invalid_display_request").await?;
    if !S::ReadingRemote::is_uuid(&body.device_id) || !href_fits(&body.href) {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    let opened = checked_edition(api, &reader, &edition, false).await?;
    let (grant, epoch) = (reader.grant.clone(), wordperch_store::uuid()?);
    let revision = in_edition(api, &reader, move |db, user, now| {
        let session = grant.session()?;
        let place = Share {
            device: &body.device_id,
            href: &body.href,
            offset: body.offset,
        };
        let owner = Owner {
            reader: user,
            edition: &edition,
            title: &opened.title,
            session: &session,
        };
        S::ReadingDisplay::share(db, owner, &place, &epoch, now)
    })
    .await?;
    Ok(ok(&revision))
}

async fn move_word<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: MoveBody = call.json(2048, "invalid_display_request").await?;
    let ids = [&body.device_id, &body.epoch, &body.operation_id];
    if !ids.iter().all(|id| S::ReadingRemote::is_uuid(id)) || !href_fits(&body.href) || body.revision < 1 {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    checked_edition(api, &reader, &edition, false).await?;
    let grant = reader.grant.clone();
    let revision = in_edition(api, &reader, move |db, user, now| {
        let session = grant.session()?;
        let command = Command {
            device: &body.device_id,
            epoch: &body.epoch,
            revision: body.revision,
            operation: &body.operation_id,
            href: &body.href,
            offset: body.offset,
        };
        S::ReadingDisplay::command(db, user, &edition, &session, &command, now)
    })
    .await?;
    Ok(ok(&revision))
}

async fn reading<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, true)
        .await?
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    let tv = verifier(&token);
    let attached = api
        .db(move |store| {
            store.read(|db| {
                let now = now();
                let device = S::ReadingDisplay::display_self(db, &tv, now)?;
                S::ReadingDisplay::attachment(db, &device, now)
            })
        })
        .await?;
    let Some(attached) = attached else {
        return Ok(private_no_content());
    };
    let phone = phone(api, attached.reader_session.clone()).await?;
    checked_edition(api, &phone, &attached.edition, false).await?;
    let shown = in_edition(api, &phone, move |db, _, now| {
        let device = S::ReadingDisplay::display_self(db, &tv, now)?;
        let Some(current) = S::ReadingDisplay::attachment(db, &device, now)? else {
            return Ok(None);
        };
        if current.edition != attached.edition || current.reader_session != attached.reader_session {
            return Ok(None);
        }
        let Attachment {
            edition,
            href,
            offset,
            title,
            revision,
            ..
        } = current;
        let word = S::ReadingDisplay::word(db, &edition, &href, offset)?;
        Ok(Some(Reading { title, word, revision }))
    })
    .await?;
    Ok(shown.map_or_else(private_no_content, |shown| ok(&shown)))
}

fn attachment_grant<S: Services>(
    db: &rusqlite::Connection,
    session: &[u8],
    now: i64,
) -> wordperch_store::Result<(wordperch_accounts_api::reader::Grant, String)> {
    if let Some(connection) = S::AccountsReader::active_connection(db)? {
        match S::AccountsReader::for_digest(db, session, &connection, now) {
            Ok(grant) => return Ok::<_, Error>((grant, connection)),
            Err(Error::Failure("sign_in_required")) => {}
            Err(other) => return Err(other),
        }
    }
    let connection = wordperch_folders_api::NATIVE;
    Ok((
        S::AccountsReader::for_digest(db, session, connection, now)?,
        connection.to_owned(),
    ))
}

pub(super) async fn phone<S: Services>(api: &Arc<Api<S>>, session: Vec<u8>) -> Result<Reader, Stop> {
    Ok(api
        .db(move |store| {
            let now = now();
            let (grant, connection) = store.read(|db| attachment_grant::<S>(db, &session, now))?;

            if grant.renew {
                store.write(|tx| S::AccountsReader::renew(tx, &grant.digest, now))?;
            }
            let linked = if connection == wordperch_folders_api::NATIVE {
                super::catalog::native::link(&grant)
            } else {
                store.read(|db| S::AccountsUpstream::of_grant(db, &grant))?
            };
            Ok(Reader {
                grant,
                linked,
                connection,
                device: None,
                scheduled: false,
                key_libraries: None,
                asking: None,
            })
        })
        .await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReportBody {
    mode: String,
    #[serde(default)]
    book_id: Option<String>,
    #[serde(default)]
    edition_id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    chapter: Option<String>,
    #[serde(default)]
    href: Option<String>,
    #[serde(default)]
    offset: Option<i32>,
    #[serde(default)]
    playing: Option<bool>,
}

#[derive(Serialize)]
struct Requests {
    commands: Vec<remote::Request>,
}

async fn book_known<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    device: &str,
    book: Option<&str>,
) -> Result<(), Stop> {
    let Some(book) = book else {
        return Ok(());
    };
    let device = device.to_owned();
    let known = api
        .db(move |store| store.read(|db| S::ReadingRemote::book_of(db, &device)))
        .await?;
    if known.as_deref() == Some(book) {
        return Ok(());
    }
    with_book(api, reader, book).await
}

async fn report<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, true).await)?;
    let body: ReportBody = call.json(2048, "invalid_display_request").await?;
    let reader = reader(api, token, true).await?;
    let device = reader
        .device
        .clone()
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    book_known(api, &reader, &device, body.book_id.as_deref()).await?;
    let report = Report {
        mode: body.mode,
        book_id: body.book_id,
        edition_id: body.edition_id,
        title: body.title,
        chapter: body.chapter,
        href: body.href,
        offset: body.offset,
        playing: body.playing,
    };
    let principal = reader.grant.id.clone();
    let (tv, told) = (device.clone(), report.clone());
    let commands = api
        .db(move |store| store.write(|tx| S::ReadingRemote::report(tx, &device, &principal, &report, now())))
        .await?;
    api.live.reported(&tv, &reader.grant.id, told);
    Ok(ok(&Requests { commands }))
}

const REQUEST_BYTES: usize = 16_384;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestBody {
    action: String,
}

async fn ask<S: Services>(api: &Arc<Api<S>>, call: &mut Call, device: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: RequestBody = call.json(REQUEST_BYTES, "invalid_display_request").await?;
    if !S::ReadingRemote::is_uuid(&device) {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    if let Some(book) = S::ReadingRemote::opens(&body.action) {
        with_book(api, &reader, book).await?;
    }
    let id = wordperch_store::uuid()?;
    let (server, tv) = (Arc::clone(api), device.clone());
    in_edition(api, &reader, move |db, user, now| {
        S::ReadingRemote::command(db, user, &device, &body.action, &id, now)?;
        held::able(&server, &device, user, &body.action)
    })
    .await?;
    api.live.asked(&tv);
    let mut reply = StatusCode::ACCEPTED.into_response();
    private(reply.headers_mut());
    Ok(reply)
}
