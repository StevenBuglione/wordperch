//! Shared reading between a reader's browser and their paired TV (Kotlin `sharedPlaybackRoutes` in
//! `display/DisplayRoutes.kt`): the browser starts and stops a session on one of its TVs, and both sides read it, its
//! text and send it numbered commands.
//!
//! Every piece of a session lives in rows ([`wordperch_reading::shared`]). Its lease holds only under the boot it was
//! written in, and the front door gives Kotlin and Rust the same boot ID, so a session either server wrote is the
//! other's too. The session's book is checked as Kotlin's `withEdition` checks it, the TV's through the session of the
//! phone that owns it; a borrowed book goes to Kotlin ([`super::book::checked_edition`]). Every refusal is answered
//! before the reply is made private.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts::{Error, now_millis};
use wordperch_crypto::tokens::verifier;
use wordperch_domain::reading::shared::{Command, is_uuid};
use wordperch_reading::shared::{self as sessions, Access};

use super::Api;
use super::account::{Call, Private, Stop, finish, library, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::{Reader, reader};
use super::reading::{href, private_no_content};
use super::support::cookie;
use super::tv::{href_fits, phone};

const DISPLAY_COOKIE: &str = "wordperch-display";

/// One route, by method and path. Without an edition, the TV's side.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Read(Option<String>),
    Text(Option<String>),
    Command(Option<String>),
    Start(String),
    Stop(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (edition, action) = if let Some(action) = local.strip_prefix("display/session") {
        (None, action)
    } else {
        let (edition, rest) = local.strip_prefix("editions/")?.split_once('/')?;
        (Some(super::segment(edition)?), rest.strip_prefix("shared-reading")?)
    };
    Some(match (method, action, edition) {
        (&Method::GET, "", edition) => Route::Read(edition),
        (&Method::GET, "/text", edition) => Route::Text(edition),
        (&Method::POST, "/commands", edition) => Route::Command(edition),
        (&Method::POST, "", Some(edition)) => Route::Start(edition),
        (&Method::DELETE, "", Some(edition)) => Route::Stop(edition),
        _ => return None,
    })
}

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    // No route here makes its reply private before it knows its answer.
    let result = if api.config.boot.is_empty() {
        Err(Stop::Unanswered)
    } else {
        match route {
            Route::Read(edition) => read(api, &call.parts, edition).await,
            Route::Text(edition) => text(api, &call.parts, edition).await,
            Route::Command(edition) => command(api, &mut call, edition).await,
            Route::Start(edition) => start(api, &mut call, edition).await,
            Route::Stop(edition) => stop(api, &call.parts, edition).await,
        }
    };
    finish(call, Private::After, result)
}

/// Whose session a request reads: the browser's for `edition`, else the TV's its cookie names.
enum Side {
    Web { edition: String, token: Option<String> },
    Tv(Option<String>),
}

/// The library must be served (503), then the side's cookie is read as Kotlin passes it on.
async fn side(api: &Arc<Api>, parts: &Parts, edition: Option<String>) -> Result<Side, Stop> {
    if let Some(edition) = edition {
        let token = token(api, parts, false).await?;
        return Ok(Side::Web { edition, token });
    }
    library(api).await?;
    Ok(Side::Tv(cookie(&parts.headers, DISPLAY_COOKIE).map(str::to_owned)))
}

fn signed_out() -> Stop {
    Stop::Fail(Error::Failure("sign_in_required"))
}

fn missing() -> Stop {
    Stop::Fail(Error::Failure("shared_session_missing"))
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_shared_command"))
}

/// Kotlin's `withShared`: the session the side may use, then the reader whose session owns it (the browser's own,
/// renewed; the phone's, for a TV), then the book's check and, in one transaction once that reader is still signed in,
/// the session found again. `None` when there is none, or it changed meanwhile.
async fn with_shared<T: Send + 'static>(
    api: &Arc<Api>,
    side: Side,
    action: impl FnOnce(&rusqlite::Connection, &str, &Access, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<Option<T>, Stop> {
    let (access, reader, again): (_, Reader, Again) = match side {
        Side::Web { edition, token } => {
            let token = token.ok_or_else(signed_out)?;
            let web = verifier(&token);
            let (e, w) = (edition.clone(), web);
            let access = api
                .db(move |store| store.read(|db| sessions::web_access(db, &e, &w, now_millis())))
                .await?;
            let reader = reader(api, Some(token), false).await?;
            let Some(access) = access else { return Ok(None) };
            let session = reader.grant.digest;
            (access, reader, Again::Web { edition, session })
        }
        Side::Tv(token) => {
            let tv = verifier(&token.ok_or_else(signed_out)?);
            let t = tv;
            let access = api
                .db(move |store| store.read(|db| sessions::tv_access(db, &t, now_millis())))
                .await?;
            let Some(access) = access else { return Ok(None) };
            (access.clone(), phone(api, access.web_session).await?, Again::Tv(tv))
        }
    };
    checked_edition(api, &reader, &access.edition, false).await?;
    in_edition(api, &reader, move |db, user, _| {
        let now = now_millis();
        let current = match again {
            Again::Web { edition, session } => sessions::web_access(db, &edition, &session, now)?,
            Again::Tv(tv) => sessions::tv_access(db, &tv, now)?,
        };
        match current {
            Some(current) if current == access => action(db, user, &current, now).map(Some),
            _ => Ok(None),
        }
    })
    .await
}

/// How the transaction finds the session again.
enum Again {
    Web { edition: String, session: [u8; 32] },
    Tv([u8; 32]),
}

/// `GET …/shared-reading` and `GET /display/session`: the session as the side sees it, reset first when it was written
/// under another boot or plays with its lease run out; 204 when there is none.
async fn read(api: &Arc<Api>, parts: &Parts, edition: Option<String>) -> Result<Response, Stop> {
    let side = side(api, parts, edition).await?;
    let boot = api.config.boot.clone();
    let session = with_shared(api, side, move |db, _, access, now| {
        sessions::snapshot(db, access, now, &boot)
    })
    .await?;
    Ok(session.map_or_else(private_no_content, |session| ok(&session)))
}

/// `GET …/text?href=`: the text of the session's current section.
async fn text(api: &Arc<Api>, parts: &Parts, edition: Option<String>) -> Result<Response, Stop> {
    let side = side(api, parts, edition).await?;
    let href = href(parts).filter(|h| href_fits(h)).ok_or_else(invalid)?;
    let text = with_shared(api, side, move |db, _, access, _| sessions::text(db, access, &href)).await?;
    Ok(ok(&text.ok_or_else(missing)?))
}

/// `SharedCommand`, read as strictly as Kotlin's `Json` reads it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CommandBody {
    epoch: String,
    revision: i32,
    operation_id: String,
    action: String,
    #[serde(default)]
    offset: Option<i32>,
    #[serde(default)]
    wpm: Option<i32>,
    #[serde(default)]
    observed_end: Option<i32>,
}

/// `POST …/commands`: one numbered command from the side, `web` for the browser and `tv` for the TV.
async fn command(api: &Arc<Api>, call: &mut Call, edition: Option<String>) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let actor = if edition.is_some() { "web" } else { "tv" };
    let side = side(api, &call.parts, edition).await?;
    let body: CommandBody = call.json(2048, "invalid_shared_command").await?;
    let command = Command {
        epoch: body.epoch,
        revision: body.revision,
        operation_id: body.operation_id,
        action: body.action,
        offset: body.offset,
        wpm: body.wpm,
        observed_end: body.observed_end,
    };
    if !command.valid() {
        return Err(invalid());
    }
    let boot = api.config.boot.clone();
    let reply = with_shared(api, side, move |db, user, access, now| {
        sessions::command(db, user, access, actor, &command, now, &boot)
    })
    .await?;
    Ok(ok(&reply.ok_or_else(missing)?))
}

/// `SharedStart`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StartBody {
    device_id: String,
    href: String,
    offset: i32,
    wpm: i32,
}

/// `POST /editions/{edition}/shared-reading`: the browser starts reading the edition on one of the reader's TVs.
async fn start(api: &Arc<Api>, call: &mut Call, edition: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, false).await?;
    let body: StartBody = call.json(2048, "invalid_shared_command").await?;
    if !is_uuid(&body.device_id) || !href_fits(&body.href) || !(60..=2400).contains(&body.wpm) {
        return Err(invalid());
    }
    let reader = reader(api, token, false).await?;
    let opened = checked_edition(api, &reader, &edition, false).await?;
    let (grant, boot) = (reader.grant.clone(), api.config.boot.clone());
    let snapshot = in_edition(api, &reader, move |db, user, _| {
        // `grant.session`, which a reader's script key has none of.
        let web = grant.session()?;
        let request = sessions::Start {
            device: &body.device_id,
            href: &body.href,
            offset: body.offset,
            wpm: body.wpm,
        };
        sessions::start(db, &edition, user, &web, &opened.title, &request, now_millis(), &boot)
    })
    .await?;
    Ok(ok(&snapshot))
}

/// `DELETE /editions/{edition}/shared-reading`: the browser ends its session on the edition, unless the TV writes it
/// and plays. No check of the book first.
async fn stop(api: &Arc<Api>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token, false).await?;
    let (grant, boot) = (reader.grant.clone(), api.config.boot.clone());
    in_edition(api, &reader, move |db, _, _| {
        sessions::stop(db, &edition, &grant.session()?, now_millis(), &boot)
    })
    .await?;
    Ok(private_no_content())
}
