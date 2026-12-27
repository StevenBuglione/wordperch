use std::sync::Arc;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::display::Display as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::Deserialize;
use wordperch_accounts_api::display;
use wordperch_core::utf16;
use wordperch_store::Error;

use super::support::{Cookie, body, cookie, error, failure, private, private_json, text};
use super::{Api, tv};
use crate::Services;

pub(super) const DISPLAY_COOKIE: &str = "wordperch-display";
const READER_COOKIE: &str = "wordperch-reader";

pub(super) fn kept<S: Services>(api: &Api<S>, token: &str, secure: bool) -> axum::http::HeaderValue {
    let cookie = Cookie {
        name: DISPLAY_COOKIE,
        value: token,
        max_age: display::SESSION_SECONDS,
        expires_epoch: false,
        path: api.cookie_path(),
        secure,
        same_site: "Strict",
    };
    cookie.header()
}

fn origin(request: &Request) -> Option<String> {
    request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

fn untrusted<S: Services>(api: &Api<S>, request: &Request) -> Option<Response> {
    (!api.trusted(origin(request).as_deref())).then(|| error(StatusCode::FORBIDDEN, "untrusted_origin"))
}

fn display_id(id: &str) -> Result<&str, Error> {
    let parts: Vec<_> = id.split('-').collect();
    let shaped = parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && id
            .bytes()
            .all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if shaped {
        Ok(id)
    } else {
        Err(Error::Failure("invalid_display_request"))
    }
}

async fn input<T: for<'de> Deserialize<'de>>(request: Request) -> Result<T, Response> {
    let bytes = body(request, 2048).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, "invalid_display_request"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct DisplayRequest {
    name: String,
    #[serde(default)]
    api_major: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Approval {
    code: String,
    #[serde(default)]
    ask_first: bool,
    #[serde(default)]
    ai: bool,
    #[serde(default)]
    ai_by_use: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    proof: String,
}

fn pairing_code(code: &str) -> Result<(), Error> {
    let shaped = code.len() == 8
        && code
            .bytes()
            .all(|b| wordperch_crypto::tokens::PAIRING_ALPHABET.contains(&b));
    if shaped {
        Ok(())
    } else {
        Err(Error::Failure("invalid_display_request"))
    }
}

async fn require_library<S: Services>(api: &Api<S>) -> Result<(), Response> {
    if api.serves_books().await {
        Ok(())
    } else {
        Err(failure(&Error::Failure("reader_unavailable")))
    }
}

async fn manage<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    token: Option<String>,
    action: impl FnOnce(&rusqlite::Transaction<'_>, &str, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> wordperch_store::Result<T> {
    api.db(move |store| {
        let now = wordperch_store::now();
        let grant = S::AccountsReader::signed_in(store, token.as_deref(), false, now)?;
        if grant.key {
            return Err(Error::Failure("sign_in_required"));
        }
        store.write(|tx| {
            let now = wordperch_store::now();
            if S::AccountsReader::source_for(tx, &grant, now)?.is_none() {
                return Err(Error::Failure("sign_in_required"));
            }
            action(tx, &grant.id, now)
        })
    })
    .await
}

fn reply(result: wordperch_store::Result<Response>) -> Response {
    result.unwrap_or_else(|e| failure(&e))
}

pub(super) async fn create<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    if let Err(refused) = require_library(api).await {
        return refused;
    }
    let input: DisplayRequest = match input(request).await {
        Ok(input) => input,
        Err(refused) => return refused,
    };
    if input.api_major.is_some_and(|major| major != 2) {
        return failure(&Error::Failure("display_client_incompatible"));
    }
    let name = utf16::trim(&input.name).to_owned();
    if !(1..=64).contains(&utf16::utf16_len(&name)) || name.chars().any(utf16::is_iso_control) {
        return failure(&Error::Failure("invalid_display_request"));
    }
    let code = api
        .db(move |store| store.write(|tx| S::AccountsDisplay::create(tx, &name, wordperch_store::now())))
        .await;
    reply(code.map(|code| private_json(StatusCode::CREATED, &code)))
}

pub(super) async fn review<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api).await {
        return refused;
    }
    let approval: Approval = match input(request).await {
        Ok(approval) => approval,
        Err(refused) => return refused,
    };
    if let Err(e) = pairing_code(&approval.code) {
        return failure(&e);
    }
    let found = manage(api, token, move |tx, user, now| {
        let by_use = S::AccountsDisplay::pays_by_use(tx, user)?;
        Ok((
            S::AccountsDisplay::inspect(tx, &approval.code, now)?,
            user.to_owned(),
            by_use,
        ))
    })
    .await;
    let (candidate, reader, by_use) = match found {
        Ok(found) => found,
        Err(refused) => return failure(&refused),
    };
    let ai = tv::lent::starts_on(api, &reader).await;
    let ai_by_use = ai.filter(|_| by_use).map(|_| false);
    let candidate = display::Candidate {
        ai,
        ai_by_use,
        ..candidate
    };
    private_json(StatusCode::OK, &candidate)
}

pub(super) async fn approve<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api).await {
        return refused;
    }
    let approval: Approval = match input(request).await {
        Ok(approval) => approval,
        Err(refused) => return refused,
    };
    if let Err(e) = pairing_code(&approval.code).and_then(|()| display_id(&id).map(drop)) {
        return failure(&e);
    }
    let reader_token = token.clone();
    let wishes = display::Wishes {
        ask_first: approval.ask_first,
        ai: display::Lending {
            on: approval.ai,
            by_use: approval.ai_by_use,
        },
    };
    let done = manage(api, token, move |tx, user, now| {
        S::AccountsDisplay::approve(tx, user, &id, &approval.code, wishes, now)?;
        if let Some(token) = reader_token {
            S::AccountsDisplay::record_provider_sign_in(tx, &token, &id)?;
        }
        Ok(())
    })
    .await;
    reply(done.map(|()| no_content()))
}

pub(super) async fn cancel<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let exchange: Exchange = match input(request).await {
        Ok(exchange) => exchange,
        Err(refused) => return refused,
    };
    if !S::Accounts::token_shaped(&exchange.proof) || display_id(&id).is_err() {
        return failure(&Error::Failure("invalid_display_request"));
    }
    let done = api
        .db(move |store| store.write(|tx| S::AccountsDisplay::cancel(tx, &id, &exchange.proof)))
        .await;
    reply(done.map(|()| no_content()))
}

pub(super) async fn exchange<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let secure = origin(&request).is_some_and(|o| o.starts_with("https:"));
    let exchange: Exchange = match input(request).await {
        Ok(exchange) => exchange,
        Err(refused) => return refused,
    };
    if !S::Accounts::token_shaped(&exchange.proof) || display_id(&id).is_err() {
        return failure(&Error::Failure("invalid_display_request"));
    }
    let redeemed = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                let (device, token) = S::AccountsDisplay::redeem(tx, &id, &exchange.proof, now)?;
                let digest = wordperch_crypto::tokens::verifier(&token);
                let reader = S::AccountsDisplay::device_principal(tx, &digest, now)?;
                Ok((device, token, reader))
            })
        })
        .await;
    reply(redeemed.map(|(device, token, reader)| {
        if let Some(reader) = reader {
            api.live.told(&reader);
        }
        let mut reply = private_json(StatusCode::OK, &device);
        reply
            .headers_mut()
            .insert(header::SET_COOKIE, kept(api, &token, secure));
        reply
    }))
}

pub(super) async fn current<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let Some(token) = cookie(request.headers(), DISPLAY_COOKIE)
        .filter(|t| S::Accounts::token_shaped(t))
        .map(str::to_owned)
    else {
        return failure(&Error::Failure("sign_in_required"));
    };
    let found = api
        .db(move |store| store.read(|db| S::AccountsDisplay::current(db, &token, wordperch_store::now())))
        .await;
    reply(found.map(|device| private_json(StatusCode::OK, &device)))
}

pub(super) async fn disconnect<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let secure = origin(&request).is_some_and(|o| o.starts_with("https:"));
    let token = cookie(request.headers(), DISPLAY_COOKIE)
        .filter(|t| S::Accounts::token_shaped(t))
        .map(str::to_owned);
    drop(request);
    if let Some(token) = token {
        let left = api
            .db(move |store| {
                store.write(|tx| {
                    let digest = wordperch_crypto::tokens::verifier(&token);
                    let device = S::AccountsDisplay::device_for(tx, &digest)?;
                    let reader = S::AccountsDisplay::device_principal(tx, &digest, wordperch_store::now())?;
                    S::AccountsDisplay::sign_out(tx, &token)?;
                    Ok(reader.zip(device))
                })
            })
            .await;
        match left {
            Ok(Some((reader, device))) => api.live.ended(&reader, &device),
            Ok(None) => {}
            Err(e) => return failure(&e),
        }
    }
    let clear = Cookie {
        name: DISPLAY_COOKIE,
        value: "",
        max_age: 0,
        expires_epoch: false,
        path: api.cookie_path(),
        secure,
        same_site: "Strict",
    };
    let mut reply = no_content();
    reply.headers_mut().insert(header::SET_COOKIE, clear.header());
    reply
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api).await {
        return refused;
    }
    let devices = manage(api, token, |tx, user, now| S::AccountsDisplay::list(tx, user, now)).await;
    reply(devices.map(|devices| private_json(StatusCode::OK, &devices)))
}

pub(super) async fn revoke<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api).await {
        return refused;
    }
    if let Err(e) = display_id(&id) {
        return failure(&e);
    }
    let done = manage(api, token, move |tx, user, _| {
        S::AccountsDisplay::revoke(tx, user, &id)?;
        Ok((user.to_owned(), id))
    })
    .await;
    reply(done.map(|(reader, device)| {
        api.live.ended(&reader, &device);
        no_content()
    }))
}

fn no_content() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}
