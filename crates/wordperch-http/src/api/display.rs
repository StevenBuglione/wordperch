//! Pairing a TV and the TV's session (Kotlin `display/DisplayRoutes.kt`).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::Deserialize;
use wordperch_accounts::{Error, display, reader, token_shaped};
use wordperch_domain::kotlin;

use super::Api;
use super::support::{Cookie, body, cookie, error, failure, private, private_json, text};

/// `wordperch-display` and `wordperch-reader` hold 43-character tokens; anything else signs nobody in.
const DISPLAY_COOKIE: &str = "wordperch-display";
const READER_COOKIE: &str = "wordperch-reader";

fn origin(request: &Request) -> Option<String> {
    request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// `trustedMutation`: the request comes from one of the installation's own origins.
fn untrusted(api: &Api, request: &Request) -> Option<Response> {
    (!api.trusted(origin(request).as_deref())).then(|| error(StatusCode::FORBIDDEN, "untrusted_origin"))
}

/// Kotlin's `displayId()`: a lower-case UUID, else 422 `invalid_display_request`.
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

/// A body of type `T` as Kotlin's `sourceRequest(…, "invalid_display_request")` reads it.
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
#[serde(deny_unknown_fields)]
struct Approval {
    code: String,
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

/// Whether a library is served, or the request back for Kotlin when that couldn't be learned.
async fn require_library(api: &Api, request: Request) -> Result<Result<Request, Response>, Request> {
    match api.library_served().await {
        None => Err(request),
        Some(false) => Ok(Err(failure(&Error::Failure("reader_unavailable")))),
        Some(true) => Ok(Ok(request)),
    }
}

/// Kotlin's `manageDisplays`: the reader the cookie signs in, still signed in the same way inside the write.
async fn manage<T: Send + 'static>(
    api: &Arc<Api>,
    token: Option<String>,
    action: impl FnOnce(&rusqlite::Transaction<'_>, &str, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> wordperch_accounts::Result<T> {
    api.db(move |store| {
        let now = wordperch_accounts::now();
        let (grant, connection) = store.read(|db| -> wordperch_accounts::Result<_> {
            let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
            Ok((reader::grant(db, token.as_deref(), &connection, now)?, connection))
        })?;
        if grant.renew {
            store.write(|tx| reader::renew(tx, &grant.digest, now))?;
        }
        store.write(|tx| {
            let now = wordperch_accounts::now();
            if !reader::still_current(tx, &grant, &connection, now)? {
                return Err(Error::Failure("sign_in_required"));
            }
            action(tx, &grant.id, now)
        })
    })
    .await
}

/// A reader's API key in the cookie: Kotlin resolves it through the key's grant.
fn keyed(request: &Request) -> bool {
    cookie(request.headers(), READER_COOKIE).is_some_and(|t| t.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX))
}

fn reply(result: wordperch_accounts::Result<Response>) -> Response {
    result.unwrap_or_else(|e| failure(&e))
}

/// `POST /api/v2/pairings`: a TV asks for a code.
pub(super) async fn create(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    let request = match require_library(api, request).await? {
        Ok(request) => request,
        Err(refused) => return Ok(refused),
    };
    let input: DisplayRequest = match input(request).await {
        Ok(input) => input,
        Err(refused) => return Ok(refused),
    };
    if input.api_major.is_some_and(|major| major != 2) {
        return Ok(failure(&Error::Failure("display_client_incompatible")));
    }
    let name = kotlin::trim(&input.name).to_owned();
    if !(1..=64).contains(&kotlin::utf16_len(&name)) || name.chars().any(kotlin::is_iso_control) {
        return Ok(failure(&Error::Failure("invalid_display_request")));
    }
    let code = api
        .db(move |store| store.write(|tx| display::create(tx, &name, wordperch_accounts::now())))
        .await;
    Ok(reply(code.map(|code| private_json(StatusCode::CREATED, &code))))
}

/// `POST /api/v2/pairings/review`: the reader's phone looks up the code the TV shows.
pub(super) async fn review(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    if keyed(&request) {
        return Err(request);
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    let request = match require_library(api, request).await? {
        Ok(request) => request,
        Err(refused) => return Ok(refused),
    };
    let approval: Approval = match input(request).await {
        Ok(approval) => approval,
        Err(refused) => return Ok(refused),
    };
    if let Err(e) = pairing_code(&approval.code) {
        return Ok(failure(&e));
    }
    let found = manage(api, token, move |tx, _, now| display::inspect(tx, &approval.code, now)).await;
    Ok(reply(found.map(|candidate| private_json(StatusCode::OK, &candidate))))
}

/// `POST /api/v2/pairings/{id}/approve`.
pub(super) async fn approve(api: &Arc<Api>, request: Request, id: String) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    if keyed(&request) {
        return Err(request);
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    let request = match require_library(api, request).await? {
        Ok(request) => request,
        Err(refused) => return Ok(refused),
    };
    let approval: Approval = match input(request).await {
        Ok(approval) => approval,
        Err(refused) => return Ok(refused),
    };
    if let Err(e) = pairing_code(&approval.code).and_then(|()| display_id(&id).map(drop)) {
        return Ok(failure(&e));
    }
    let reader_token = token.clone();
    let done = manage(api, token, move |tx, user, now| {
        display::approve(tx, user, &id, &approval.code, now)?;
        if let Some(token) = reader_token {
            display::record_provider_sign_in(tx, &token, &id)?;
        }
        Ok(())
    })
    .await;
    Ok(reply(done.map(|()| no_content())))
}

/// `POST /api/v2/pairings/{id}/cancel`: the TV drops its code. Needs no library.
pub(super) async fn cancel(api: &Arc<Api>, request: Request, id: String) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    let exchange: Exchange = match input(request).await {
        Ok(exchange) => exchange,
        Err(refused) => return Ok(refused),
    };
    if !token_shaped(&exchange.proof) || display_id(&id).is_err() {
        return Ok(failure(&Error::Failure("invalid_display_request")));
    }
    let done = api
        .db(move |store| store.write(|tx| display::cancel(tx, &id, &exchange.proof)))
        .await;
    Ok(reply(done.map(|()| no_content())))
}

/// `POST /api/v2/pairings/{id}/exchange`: the approved TV takes its session.
pub(super) async fn exchange(api: &Arc<Api>, request: Request, id: String) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    let secure = origin(&request).is_some_and(|o| o.starts_with("https:"));
    let exchange: Exchange = match input(request).await {
        Ok(exchange) => exchange,
        Err(refused) => return Ok(refused),
    };
    if !token_shaped(&exchange.proof) || display_id(&id).is_err() {
        return Ok(failure(&Error::Failure("invalid_display_request")));
    }
    let redeemed = api
        .db(move |store| store.write(|tx| display::redeem(tx, &id, &exchange.proof, wordperch_accounts::now())))
        .await;
    Ok(reply(redeemed.map(|(device, token)| {
        let mut reply = private_json(StatusCode::OK, &device);
        let cookie = Cookie {
            name: DISPLAY_COOKIE,
            value: &token,
            max_age: display::SESSION_SECONDS,
            expires_epoch: false,
            path: api.cookie_path(),
            secure,
            same_site: "Strict",
        };
        reply.headers_mut().insert(header::SET_COOKIE, cookie.header());
        reply
    })))
}

/// `GET /api/v2/display`: the TV's view of itself.
pub(super) async fn current(api: &Arc<Api>, request: Request) -> Response {
    let Some(token) = cookie(request.headers(), DISPLAY_COOKIE)
        .filter(|t| token_shaped(t))
        .map(str::to_owned)
    else {
        return failure(&Error::Failure("sign_in_required"));
    };
    let found = api
        .db(move |store| store.read(|db| display::current(db, &token, wordperch_accounts::now())))
        .await;
    reply(found.map(|device| private_json(StatusCode::OK, &device)))
}

/// `DELETE /api/v2/display`: the TV signs out. Its cookie is cleared without `Expires`, unlike a reader's.
pub(super) async fn disconnect(api: &Arc<Api>, request: Request) -> Response {
    if let Some(refused) = untrusted(api, &request) {
        return refused;
    }
    let secure = origin(&request).is_some_and(|o| o.starts_with("https:"));
    let token = cookie(request.headers(), DISPLAY_COOKIE)
        .filter(|t| token_shaped(t))
        .map(str::to_owned);
    drop(request);
    if let Some(token) = token
        && let Err(e) = api
            .db(move |store| store.write(|tx| display::sign_out(tx, &token)))
            .await
    {
        return failure(&e);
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

/// `GET /api/v2/devices`: the reader's TVs.
pub(super) async fn list(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if keyed(&request) {
        return Err(request);
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api, request).await? {
        return Ok(refused);
    }
    let devices = manage(api, token, |tx, user, now| display::list(tx, user, now)).await;
    Ok(reply(devices.map(|devices| private_json(StatusCode::OK, &devices))))
}

/// `DELETE /api/v2/devices/{id}`: the reader removes a TV.
pub(super) async fn revoke(api: &Arc<Api>, request: Request, id: String) -> Result<Response, Request> {
    if let Some(refused) = untrusted(api, &request) {
        return Ok(refused);
    }
    if keyed(&request) {
        return Err(request);
    }
    let token = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    if let Err(refused) = require_library(api, request).await? {
        return Ok(refused);
    }
    if let Err(e) = display_id(&id) {
        return Ok(failure(&e));
    }
    let done = manage(api, token, move |tx, user, _| display::revoke(tx, user, &id)).await;
    Ok(reply(done.map(|()| no_content())))
}

fn no_content() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}
