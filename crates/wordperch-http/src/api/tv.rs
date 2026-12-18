//! A reader's phone and their paired TV (Kotlin `display/DisplayRoutes.kt`): the word the phone puts on the TV and its
//! moves, the TV reading it, the TV's reports of what it shows, and the phone's requests as the TV's remote.
//!
//! Every piece of this lives in rows (`display_reader_session`, `display_command_receipt`, `display_now`,
//! `display_remote_command`) whose leases and lapses are read from their times on the next request. None of it is
//! kept in memory or tied to a boot, so a restart loses none of it. A book the TV names, or the phone asks it to open,
//! is checked as Kotlin's `withBook` checks it ([`super::book::with_book`]).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, now, reader as accounts, upstream};
use wordperch_crypto::tokens::verifier;
use wordperch_domain::kotlin;
use wordperch_reading::display::{self, Attachment, Command, Reading, Share};
use wordperch_reading::remote::{self, Report, is_uuid};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition, with_book};
use super::catalog::{Reader, reader};
use super::reading::private_no_content;
use super::support::private;

/// One route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Share(String),
    Move(String),
    Reading,
    Report,
    Request(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "display/reading") => return Some(Route::Reading),
        (&Method::PUT, "display/now") => return Some(Route::Report),
        _ => {}
    }
    if let Some(device) = local.strip_prefix("devices/").and_then(|d| d.strip_suffix("/commands")) {
        return (method == Method::POST).then(|| super::segment(device).map(Route::Request))?;
    }
    let edition = super::segment(local.strip_prefix("editions/")?.strip_suffix("/display")?)?;
    match *method {
        Method::POST => Some(Route::Share(edition)),
        Method::PUT => Some(Route::Move(edition)),
        _ => None,
    }
}

/// Answers a route, or gives the request back unanswered (`Api::fallback` answers Ktor's bare 500).
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Share(edition) => (Private::After, share(api, &mut call, edition).await),
        Route::Move(edition) => (Private::After, move_word(api, &mut call, edition).await),
        Route::Reading => (Private::After, reading(api, &call.parts).await),
        Route::Report => (Private::Before, report(api, &mut call).await),
        Route::Request(device) => (Private::After, ask(api, &mut call, device).await),
    };
    finish(call, private, result)
}

/// `DisplayReadingInput`, read as strictly as Kotlin's `Json` reads it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ShareBody {
    device_id: String,
    href: String,
    offset: i32,
}

/// `DisplayCommand`.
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

/// A section's name as the display routes take it: 1 to 1024 UTF-16 units.
pub(super) fn href_fits(href: &str) -> bool {
    (1..=1024).contains(&kotlin::utf16_len(href))
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_display_request"))
}

/// `POST /editions/{edition}/display`: the phone puts the word at its place in the edition on one of its TVs.
async fn share(api: &Arc<Api>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: ShareBody = call.json(2048, "invalid_display_request").await?;
    if !is_uuid(&body.device_id) || !href_fits(&body.href) {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    let opened = checked_edition(api, &reader, &edition, false).await?;
    let (grant, epoch) = (reader.grant.clone(), wordperch_accounts::uuid()?);
    let revision = in_edition(api, &reader, move |db, user, now| {
        // `grant.session`, which a reader's script key has none of.
        let session = grant.session()?;
        let place = Share {
            device: &body.device_id,
            href: &body.href,
            offset: body.offset,
        };
        display::share(db, user, &edition, &opened.title, &session, &place, &epoch, now)
    })
    .await?;
    Ok(ok(&revision))
}

/// `PUT /editions/{edition}/display`: the phone moves the word by one revision while its lease on the TV holds.
async fn move_word(api: &Arc<Api>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: MoveBody = call.json(2048, "invalid_display_request").await?;
    let ids = [&body.device_id, &body.epoch, &body.operation_id];
    if !ids.iter().all(|id| is_uuid(id)) || !href_fits(&body.href) || body.revision < 1 {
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
        display::command(db, user, &edition, &session, &command, now)
    })
    .await?;
    Ok(ok(&revision))
}

/// `GET /display/reading`: the word the TV shows, read through the session of the phone that put it there; 204 when
/// nothing is attached. Kotlin checks the library by throwing, which answers alike.
async fn reading(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, true)
        .await?
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    let tv = verifier(&token);
    let attached = api
        .db(move |store| {
            store.read(|db| {
                let now = now();
                let device = display::display_self(db, &tv, now)?;
                display::attachment(db, &device, now)
            })
        })
        .await?;
    let Some(attached) = attached else {
        return Ok(private_no_content());
    };
    let phone = phone(api, attached.reader_session.clone()).await?;
    checked_edition(api, &phone, &attached.edition, false).await?;
    let shown = in_edition(api, &phone, move |db, _, now| {
        let device = display::display_self(db, &tv, now)?;
        let Some(current) = display::attachment(db, &device, now)? else {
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
        let word = display::word(db, &edition, &href, offset)?;
        Ok(Some(Reading { title, word, revision }))
    })
    .await?;
    Ok(shown.map_or_else(private_no_content, |shown| ok(&shown)))
}

/// Kotlin's `grantForDigest`: the reader whose session put the word on the TV, renewing the session when it's due.
pub(super) async fn phone(api: &Arc<Api>, session: Vec<u8>) -> Result<Reader, Stop> {
    Ok(api
        .db(move |store| {
            let now = now();
            let (grant, connection) = store.read(|db| {
                let connection = accounts::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                Ok::<_, Error>((accounts::for_digest(db, &session, &connection, now)?, connection))
            })?;
            if grant.renew {
                store.write(|tx| accounts::renew(tx, &grant.digest, now))?;
            }
            let linked = store.read(|db| upstream::of_grant(db, &grant))?;
            Ok(Reader {
                grant,
                linked,
                connection,
                device: None,
                scheduled: false,
                key_libraries: None,
            })
        })
        .await?)
}

/// `DisplayNowInput`.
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

/// `DisplayNowReply`.
#[derive(Serialize)]
struct Requests {
    commands: Vec<remote::Request>,
}

/// `PUT /display/now`: the TV says what it shows and takes the phone's requests. A book it names other than the one it
/// named last is checked first, before the report itself. No check that the TV is still paired the same way follows.
async fn report(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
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
    if let Some(book) = &body.book_id {
        let d = device.clone();
        let known = api.db(move |store| store.read(|db| remote::book_of(db, &d))).await?;
        if known.as_ref() != Some(book) {
            with_book(api, &reader, book).await?;
        }
    }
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
    let commands = api
        .db(move |store| store.write(|tx| remote::report(tx, &device, &principal, &report, now())))
        .await?;
    Ok(ok(&Requests { commands }))
}

/// `RemoteCommandInput`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestBody {
    action: String,
}

/// `POST /devices/{id}/commands`: the phone asks its TV to pause, play, turn a page or open a book. 202 with no body.
async fn ask(api: &Arc<Api>, call: &mut Call, device: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: RequestBody = call.json(2048, "invalid_display_request").await?;
    // `displayId()` is an argument of the call, read before the reader.
    if !is_uuid(&device) {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    if let Some(book) = remote::opens(&body.action) {
        with_book(api, &reader, book).await?;
    }
    let id = wordperch_accounts::uuid()?;
    in_edition(api, &reader, move |db, user, now| {
        remote::command(db, user, &device, &body.action, &id, now)
    })
    .await?;
    let mut reply = StatusCode::ACCEPTED.into_response();
    private(reply.headers_mut());
    Ok(reply)
}
