//! Managing scripts' API keys (Kotlin `keys/ApiKeyRoutes.kt`). Listing a reader's keys needs their Kavita
//! libraries, so `GET /api/v2/me/keys` lives with the catalogue reads in `catalog.rs`.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_accounts::{Error, keys, owner, reader};
use wordperch_domain::kotlin;

use super::Api;
use super::support::{body, cookie, error, failure, failure_after_private, private_json, text};

pub(super) const OWNER_COOKIE: &str = "wordperch-owner";
const READER_COOKIE: &str = "wordperch-reader";

fn origin(request: &Request) -> Option<&str> {
    request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

/// Kotlin's `keyId`: at most 64 characters, else 404 `api_key_not_found`.
fn key_id(id: &str) -> Result<(), Response> {
    if kotlin::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(failure(&Error::Failure("api_key_not_found")))
    }
}

/// Kotlin's `sourceOwner` for a browser: a trusted origin, then a live owner session.
async fn source_owner(api: &Arc<Api>, trusted: bool, token: Option<String>) -> Result<(), Response> {
    if !trusted {
        return Err(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    owner_session(api, token).await
}

fn owner_token(request: &Request) -> Option<String> {
    cookie(request.headers(), OWNER_COOKIE).map(str::to_owned)
}

fn reader_token(request: &Request) -> Option<String> {
    cookie(request.headers(), READER_COOKIE).map(str::to_owned)
}

/// Kotlin's `owner(ctx)`: a live owner session, else 403 `owner_required`.
pub(super) async fn owner_session(api: &Arc<Api>, token: Option<String>) -> Result<(), Response> {
    let found = api
        .db(move |store| store.read(|db| owner::for_session(db, token.as_deref(), wordperch_accounts::now())))
        .await;
    match found {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(error(StatusCode::FORBIDDEN, "owner_required")),
        Err(e) => Err(failure(&e)),
    }
}

/// Kotlin's `reader()` on the key routes: the reader the cookie signs in, or `None` to give the request to Kotlin.
async fn signed_in_reader(api: &Arc<Api>, token: Option<String>) -> Option<Result<String, Response>> {
    if token
        .as_deref()
        .is_some_and(|t| t.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX))
    {
        return None;
    }
    if !api.library_served().await? {
        return Some(Err(failure(&Error::Failure("reader_unavailable"))));
    }
    let principal = api
        .db(move |store| {
            let now = wordperch_accounts::now();
            let grant = store.read(|db| -> wordperch_accounts::Result<_> {
                let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                reader::grant(db, token.as_deref(), &connection, now)
            });
            let grant = match grant {
                Ok(grant) => grant,
                // `principalOf` turns any reader failure into "nobody signed in".
                Err(Error::Failure(_)) => return Err(Error::Failure("sign_in_required")),
                Err(e) => return Err(e),
            };
            if grant.renew {
                store.write(|tx| reader::renew(tx, &grant.digest, now))?;
            }
            Ok(grant.id)
        })
        .await;
    Some(principal.map_err(|e| failure(&e)))
}

async fn input(request: Request) -> Result<keys::Input, Response> {
    let bytes = body(request, 8_000).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, "invalid_api_key"))
}

async fn create(api: &Arc<Api>, principal: Option<String>, input: keys::Input) -> Response {
    let created = api
        .db(move |store| store.write(|tx| keys::create(tx, principal.as_deref(), &input, wordperch_accounts::now())))
        .await;
    // Kotlin made the reply private before creating the key, so a failure repeats those headers.
    created.map_or_else(
        |e| failure_after_private(&e),
        |created| private_json(StatusCode::CREATED, &created),
    )
}

async fn revoke(api: &Arc<Api>, principal: Option<String>, id: String) -> Response {
    let done = api
        .db(move |store| store.write(|tx| keys::revoke(tx, principal.as_deref(), &id, wordperch_accounts::now())))
        .await;
    // Kotlin answers a revocation with a bare 204.
    done.map_or_else(|e| failure(&e), |()| StatusCode::NO_CONTENT.into_response())
}

/// `GET /api/v2/admin/keys`.
pub(super) async fn admin_list(api: &Arc<Api>, request: Request) -> Response {
    if let Err(refused) = owner_session(api, owner_token(&request)).await {
        return refused;
    }
    let list = api
        .db(|store| store.read(|db| keys::list(db, None, wordperch_accounts::now())))
        .await;
    list.map_or_else(|e| failure(&e), |list| private_json(StatusCode::OK, &list))
}

/// `POST /api/v2/admin/keys`.
pub(super) async fn admin_create(api: &Arc<Api>, request: Request) -> Response {
    if let Err(refused) = source_owner(api, api.trusted(origin(&request)), owner_token(&request)).await {
        return refused;
    }
    match input(request).await {
        Ok(input) => create(api, None, input).await,
        Err(refused) => refused,
    }
}

/// `DELETE /api/v2/admin/keys/{id}`.
pub(super) async fn admin_revoke(api: &Arc<Api>, request: Request, id: String) -> Response {
    if let Err(refused) = source_owner(api, api.trusted(origin(&request)), owner_token(&request)).await {
        return refused;
    }
    if let Err(refused) = key_id(&id) {
        return refused;
    }
    revoke(api, None, id).await
}

/// `POST /api/v2/me/keys`.
pub(super) async fn reader_create(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if !api.trusted(origin(&request)) {
        return Ok(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    let principal = match signed_in_reader(api, reader_token(&request)).await {
        None => return Err(request),
        Some(Err(refused)) => return Ok(refused),
        Some(Ok(principal)) => principal,
    };
    Ok(match input(request).await {
        Ok(input) => create(api, Some(principal), input).await,
        Err(refused) => refused,
    })
}

/// `DELETE /api/v2/me/keys/{id}`.
pub(super) async fn reader_revoke(api: &Arc<Api>, request: Request, id: String) -> Result<Response, Request> {
    if !api.trusted(origin(&request)) {
        return Ok(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    let principal = match signed_in_reader(api, reader_token(&request)).await {
        None => return Err(request),
        Some(Err(refused)) => return Ok(refused),
        Some(Ok(principal)) => principal,
    };
    if let Err(refused) = key_id(&id) {
        return Ok(refused);
    }
    Ok(revoke(api, Some(principal), id).await)
}
