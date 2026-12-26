use std::sync::Arc;
use wordperch_accounts_api::local::Local as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts_api::reader;
use wordperch_permissions_api::Permission;
use wordperch_store::Store;

use super::support::{Cookie, cookie, cookie_first, error, failure, failure_after_private, private_json, query};
use super::{Api, access};
use crate::Services;

const READER_COOKIE_SECONDS: i64 = reader::COOKIE_SECONDS;

enum Me {
    Reader(reader::Profile),
    Owner(String),
    Nobody,
    ReaderFailed(wordperch_store::Error),
}

pub(super) async fn me<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let reader = cookie(request.headers(), "wordperch-reader").map(str::to_owned);
    let administers = match access::of_request(&request) {
        Ok(admitted) => admitted.may::<S>(Permission::ManageServer),
        Err(e) => return failure(&e),
    };
    let answer = api
        .db(move |store| {
            let now = wordperch_store::now();
            if let Some(token) = reader {
                let profile = reader_profile::<S>(store, &token, now);
                return Ok(profile.map_or_else(Me::ReaderFailed, Me::Reader));
            }
            let name = if administers {
                store.read(S::AccountsOwner::name)?
            } else {
                None
            };
            Ok(name.map_or(Me::Nobody, Me::Owner))
        })
        .await;
    match answer {
        Ok(Me::Reader(profile)) => private_json(StatusCode::OK, &profile),
        Ok(Me::Owner(name)) => private_json(
            StatusCode::OK,
            &serde_json::json!({ "name": name, "role": "instance_administrator" }),
        ),
        Ok(Me::Nobody) => error(StatusCode::UNAUTHORIZED, "sign_in_required"),
        Ok(Me::ReaderFailed(e)) => failure_after_private(&e),
        Err(e) => failure(&e),
    }
}

pub(super) async fn logout<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let token = cookie(request.headers(), "wordperch-reader").map(str::to_owned);
    if let Some(token) = token {
        let signed_out = token.clone();
        let ended = api
            .db(move |store| store.write(|tx| S::AccountsReader::sign_out(tx, &signed_out)))
            .await;
        match ended {
            Ok(Some(reader)) => api.invalidate_study(&reader, &token),
            Ok(None) => {}
            Err(e) => return failure(&e),
        }
    }
    cleared(api, &origin)
}

pub(super) fn signed_in_reply<S: Services, T: Serialize>(
    api: &Api<S>,
    token: &str,
    profile: &T,
    origin: &str,
) -> Response {
    let cookie = Cookie {
        name: "wordperch-reader",
        value: token,
        max_age: READER_COOKIE_SECONDS,
        expires_epoch: false,
        path: api.cookie_path(),
        secure: origin.starts_with("https:"),
        same_site: "Strict",
    };
    cookie_first(private_json(StatusCode::OK, profile), &cookie)
}

pub(super) fn cleared<S: Services>(api: &Api<S>, origin: &str) -> Response {
    let clear = Cookie {
        name: "wordperch-reader",
        value: "",
        max_age: 0,
        expires_epoch: true,
        path: api.cookie_path(),
        secure: origin.starts_with("https:"),
        same_site: "Strict",
    };
    let mut reply = axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT);
    reply.headers_mut().insert(header::SET_COOKIE, clear.header());
    super::support::private(reply.headers_mut());
    reply
}

pub(super) async fn capabilities<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let display = query(request.uri(), "displayMajor");
    if display.is_some_and(|major| major != "2") {
        return failure_after_private(&wordperch_store::Error::Failure("display_client_incompatible"));
    }
    let served = api.serves_library().await;
    private_json(
        StatusCode::OK,
        &serde_json::json!({ "apiMajor": 2, "libraryConfigured": served, "displayMajor": 2 }),
    )
}

pub(super) fn reader_profile<S: Services>(
    store: &Store,
    token: &str,
    now: i64,
) -> wordperch_store::Result<reader::Profile> {
    let (grant, permissions, library_available, username, helpers) =
        store.read(|db| -> wordperch_store::Result<_> {
            let grant = S::AccountsLocal::profile(db, Some(token), now)?;
            let permissions = S::AccountsPermissions::read(db, &grant.id)?;
            let available = S::AccountsReader::source_for(db, &grant, now)?.is_some();
            let username = S::AccountsLocal::username(db, &grant.id)?;
            let helpers = super::helpers::allowed::<S>(db, &grant.id).is_ok().then_some(true);
            Ok((grant, permissions, (!available).then_some(false), username, helpers))
        })?;
    if grant.renew {
        store.write(|tx| S::AccountsReader::renew(tx, &grant.digest, now))?;
    }
    Ok(reader::Profile {
        id: grant.id,
        name: grant.name,
        role: "reader",
        library_available,
        word_perch_account: username.is_some().then_some(true),
        finish_account: username.is_none().then_some(true),
        username,
        helpers,
        permissions,
    })
}
