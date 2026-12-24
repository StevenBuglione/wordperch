use std::sync::Arc;
use wordperch_reading_api::shared::Shared as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use wordperch_core::reading::shared::{Command, is_uuid};
use wordperch_crypto::tokens::verifier;
use wordperch_reading_api::shared as sessions;
use wordperch_reading_api::shared::Access;
use wordperch_store::{Error, now_millis};

use super::Api;
use super::account::{Call, Private, Stop, finish, library, ok, token, trusted, untrusted};
use super::book::{checked_edition, in_edition};
use super::catalog::{Reader, reader};
use super::reading::{href, private_no_content};
use super::support::cookie;
use super::tv::{href_fits, phone};
use crate::Services;
use crate::api::access::Token;

const DISPLAY_COOKIE: &str = "wordperch-display";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Read(Option<String>),
    Text(Option<String>),
    Command(Option<String>),
    Start(String),
    Stop(String),
}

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

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Read(edition) => read(api, &call.parts, edition).await,
        Route::Text(edition) => text(api, &call.parts, edition).await,
        Route::Command(edition) => command(api, &mut call, edition).await,
        Route::Start(edition) => start(api, &mut call, edition).await,
        Route::Stop(edition) => stop(api, &call.parts, edition).await,
    };
    Ok(finish(Private::After, result))
}

enum Side {
    Web { edition: String, token: Option<Token> },
    Tv(Option<Token>),
}

async fn side<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: Option<String>) -> Result<Side, Stop> {
    if let Some(edition) = edition {
        let token = token(api, parts, false).await?;
        return Ok(Side::Web { edition, token });
    }
    library(api).await?;
    Ok(Side::Tv(
        cookie(&parts.headers, DISPLAY_COOKIE).map(|t| Token::of(parts, t.to_owned())),
    ))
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

async fn with_shared<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    side: Side,
    action: impl FnOnce(&rusqlite::Connection, &str, &Access, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<Option<T>, Stop> {
    let (access, reader, again): (_, Reader, Again) = match side {
        Side::Web { edition, token } => {
            let token = token.ok_or_else(signed_out)?;
            let web = verifier(&token);
            let (e, w) = (edition.clone(), web);
            let access = api
                .db(move |store| store.read(|db| S::ReadingShared::web_access(db, &e, &w, now_millis())))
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
                .db(move |store| store.read(|db| S::ReadingShared::tv_access(db, &t, now_millis())))
                .await?;
            let Some(access) = access else { return Ok(None) };
            (access.clone(), phone(api, access.web_session).await?, Again::Tv(tv))
        }
    };
    checked_edition(api, &reader, &access.edition, false).await?;
    in_edition(api, &reader, move |db, user, _| {
        let now = now_millis();
        let current = match again {
            Again::Web { edition, session } => S::ReadingShared::web_access(db, &edition, &session, now)?,
            Again::Tv(tv) => S::ReadingShared::tv_access(db, &tv, now)?,
        };
        match current {
            Some(current) if current == access => action(db, user, &current, now).map(Some),
            _ => Ok(None),
        }
    })
    .await
}

enum Again {
    Web { edition: String, session: [u8; 32] },
    Tv([u8; 32]),
}

async fn read<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: Option<String>) -> Result<Response, Stop> {
    let side = side(api, parts, edition).await?;
    let boot = api.config.boot.clone();
    let session = with_shared(api, side, move |db, _, access, now| {
        S::ReadingShared::snapshot(db, access, now, &boot)
    })
    .await?;
    Ok(session.map_or_else(private_no_content, |session| ok(&session)))
}

async fn text<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: Option<String>) -> Result<Response, Stop> {
    let side = side(api, parts, edition).await?;
    let href = href(parts).filter(|h| href_fits(h)).ok_or_else(invalid)?;
    let text = with_shared(api, side, move |db, _, access, _| {
        S::ReadingShared::text(db, access, &href)
    })
    .await?;
    Ok(ok(&text.ok_or_else(missing)?))
}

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

async fn command<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: Option<String>) -> Result<Response, Stop> {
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
        let sender = sessions::Sender { user, access, actor };
        S::ReadingShared::command(db, sender, &command, now, &boot)
    })
    .await?;
    Ok(ok(&reply.ok_or_else(missing)?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StartBody {
    device_id: String,
    href: String,
    offset: i32,
    wpm: i32,
}

async fn start<S: Services>(api: &Arc<Api<S>>, call: &mut Call, edition: String) -> Result<Response, Stop> {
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
        let web = grant.session()?;
        let request = sessions::Start {
            device: &body.device_id,
            href: &body.href,
            offset: body.offset,
            wpm: body.wpm,
        };
        let owner = sessions::Owner {
            edition: &edition,
            user,
            web: &web,
            title: &opened.title,
        };
        S::ReadingShared::start(db, owner, &request, now_millis(), &boot)
    })
    .await?;
    Ok(ok(&snapshot))
}

async fn stop<S: Services>(api: &Arc<Api<S>>, parts: &Parts, edition: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token, false).await?;
    let (grant, boot) = (reader.grant.clone(), api.config.boot.clone());
    in_edition(api, &reader, move |db, _, _| {
        S::ReadingShared::stop(db, &edition, &grant.session()?, now_millis(), &boot)
    })
    .await?;
    Ok(private_no_content())
}
