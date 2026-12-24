use std::sync::Arc;
use wordperch_accounts_api::keys::Keys as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_accounts_api::keys;
use wordperch_core::utf16;
use wordperch_store::Error;

use super::Api;
use super::support::{body, cookie, error, failure, failure_after_private, private_json, text};
use crate::Services;

const READER_COOKIE: &str = "wordperch-reader";

fn origin(request: &Request) -> Option<&str> {
    request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

fn key_id(id: &str) -> Result<(), Response> {
    if utf16::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(failure(&Error::Failure("api_key_not_found")))
    }
}

fn reader_token(request: &Request) -> Option<String> {
    cookie(request.headers(), READER_COOKIE).map(str::to_owned)
}

async fn signed_in_reader<S: Services>(api: &Arc<Api<S>>, token: Option<String>) -> Result<String, Response> {
    if !api.serves_library().await {
        return Err(failure(&Error::Failure("reader_unavailable")));
    }
    let principal = api
        .db(move |store| {
            let now = wordperch_store::now();
            let grant = store.read(|db| -> wordperch_store::Result<_> {
                let connection = S::AccountsReader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                S::AccountsReader::grant(db, token.as_deref(), &connection, now)
            });
            let grant = match grant {
                Ok(grant) => grant,
                Err(Error::Failure(_)) => return Err(Error::Failure("sign_in_required")),
                Err(e) => return Err(e),
            };
            if grant.renew {
                store.write(|tx| S::AccountsReader::renew(tx, &grant.digest, now))?;
            }
            Ok(grant.id)
        })
        .await;
    principal.map_err(|e| failure(&e))
}

async fn input(request: Request) -> Result<keys::Input, Response> {
    let bytes = body(request, 8_000).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, "invalid_api_key"))
}

async fn create<S: Services>(api: &Arc<Api<S>>, principal: Option<String>, input: keys::Input) -> Response {
    let created = api
        .db(move |store| {
            store.write(|tx| S::AccountsKeys::create(tx, principal.as_deref(), &input, wordperch_store::now()))
        })
        .await;
    created.map_or_else(
        |e| failure_after_private(&e),
        |created| private_json(StatusCode::CREATED, &created),
    )
}

async fn revoke<S: Services>(api: &Arc<Api<S>>, principal: Option<String>, id: String) -> Response {
    let done = api
        .db(move |store| {
            store.write(|tx| S::AccountsKeys::revoke(tx, principal.as_deref(), &id, wordperch_store::now()))
        })
        .await;
    done.map_or_else(|e| failure(&e), |()| StatusCode::NO_CONTENT.into_response())
}

pub(super) async fn admin_list<S: Services>(api: &Arc<Api<S>>) -> Response {
    let list = api
        .db(|store| store.read(|db| S::AccountsKeys::list(db, None, wordperch_store::now())))
        .await;
    list.map_or_else(|e| failure(&e), |list| private_json(StatusCode::OK, &list))
}

pub(super) async fn admin_create<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if !api.trusted(origin(&request)) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    match input(request).await {
        Ok(input) => create(api, None, input).await,
        Err(refused) => refused,
    }
}

pub(super) async fn admin_revoke<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if !api.trusted(origin(&request)) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    if let Err(refused) = key_id(&id) {
        return refused;
    }
    revoke(api, None, id).await
}

pub(super) async fn reader_create<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if !api.trusted(origin(&request)) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    let principal = match signed_in_reader(api, reader_token(&request)).await {
        Err(refused) => return refused,
        Ok(principal) => principal,
    };
    match input(request).await {
        Ok(input) => create(api, Some(principal), input).await,
        Err(refused) => refused,
    }
}

pub(super) async fn reader_revoke<S: Services>(api: &Arc<Api<S>>, request: Request, id: String) -> Response {
    if !api.trusted(origin(&request)) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    let principal = match signed_in_reader(api, reader_token(&request)).await {
        Err(refused) => return refused,
        Ok(principal) => principal,
    };
    if let Err(refused) = key_id(&id) {
        return refused;
    }
    revoke(api, Some(principal), id).await
}
