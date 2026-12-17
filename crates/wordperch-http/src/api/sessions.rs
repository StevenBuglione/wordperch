//! `/me`, signing out and the server's capabilities (Kotlin `library/SessionRoutes.kt`).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use wordperch_accounts::{owner, permissions, reader};
use wordperch_store::Store;

use super::Api;
use super::support::{Cookie, cookie, error, failure, failure_after_private, private_json, query};

/// The shape of a reader's API key in a cookie; Kotlin resolves those through the key's grant.
fn api_key_shaped(token: &str) -> bool {
    token
        .strip_prefix(wordperch_crypto::tokens::API_KEY_PREFIX)
        .is_some_and(wordperch_accounts::token_shaped)
}

enum Me {
    Reader(reader::Profile),
    Owner(String),
    Nobody,
    /// The reader cookie didn't sign anyone in. Kotlin had made the reply private before, so the headers repeat.
    ReaderFailed(wordperch_accounts::Error),
}

/// `GET /api/v2/me`: a reader cookie wins over an owner cookie, even an invalid one, while a library is served.
pub(super) async fn me(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let reader = cookie(request.headers(), "wordperch-reader").map(str::to_owned);
    let owner = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    // A reader's API key in the cookie is resolved through the key's grant, which stays in Kotlin.
    if reader.as_deref().is_some_and(api_key_shaped) {
        return Err(request);
    }
    let mut served = false;
    if reader.is_some() {
        let Some(answer) = api.library_served().await else {
            return Err(request);
        };
        served = answer;
    }
    let answer = api
        .db(move |store| {
            let now = wordperch_accounts::now();
            let reader = reader.filter(|_| served);
            if let Some(token) = reader {
                let profile = reader_profile(store, &token, now);
                return Ok(profile.map_or_else(Me::ReaderFailed, Me::Reader));
            }
            Ok(store
                .read(|db| owner::for_session(db, owner.as_deref(), now))?
                .map_or(Me::Nobody, Me::Owner))
        })
        .await;
    Ok(match answer {
        Ok(Me::Reader(profile)) => private_json(StatusCode::OK, &profile),
        Ok(Me::Owner(name)) => private_json(
            StatusCode::OK,
            &serde_json::json!({ "name": name, "role": "instance_administrator" }),
        ),
        Ok(Me::Nobody) => error(StatusCode::UNAUTHORIZED, "sign_in_required"),
        Ok(Me::ReaderFailed(e)) => failure_after_private(&e),
        Err(e) => failure(&e),
    })
}

/// `POST /api/v2/auth/logout`: ends the reader's session and clears the cookie, signed in or not.
pub(super) async fn logout(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return Ok(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    };
    let token = cookie(request.headers(), "wordperch-reader").map(str::to_owned);
    if let Some(token) = token {
        let Some(served) = api.library_served().await else {
            return Err(request);
        };
        if served {
            // Kotlin also fences the study work the session started; it keeps that memory until study moves (M7).
            let signed_out = token.clone();
            let ended = api
                .db(move |store| store.write(|tx| reader::sign_out(tx, &signed_out)))
                .await;
            match ended {
                Ok(Some(reader)) => api.invalidate_study(&reader, &token).await,
                Ok(None) => {}
                Err(e) => return Ok(failure(&e)),
            }
        }
    }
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
    Ok(reply)
}

/// `GET /api/v2/capabilities`.
pub(super) async fn capabilities(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let display = query(request.uri(), "displayMajor").map(std::borrow::Cow::into_owned);
    if display.is_some_and(|major| major != "2") {
        // Kotlin made the reply private before it threw.
        return Ok(failure_after_private(&wordperch_accounts::Error::Failure(
            "display_client_incompatible",
        )));
    }
    let Some(served) = api.library_served().await else {
        return Err(request);
    };
    Ok(private_json(
        StatusCode::OK,
        &serde_json::json!({ "apiMajor": 2, "libraryConfigured": served, "displayMajor": 2 }),
    ))
}

/// The reader `token` signs in, with their permissions, renewing the session when it's due (Kotlin
/// `Library.profile`).
pub(super) fn reader_profile(store: &Store, token: &str, now: i64) -> wordperch_accounts::Result<reader::Profile> {
    let (grant, permissions) = store.read(|db| -> wordperch_accounts::Result<_> {
        let connection =
            reader::active_connection(db)?.ok_or(wordperch_accounts::Error::Failure("sign_in_required"))?;
        let grant = reader::grant(db, Some(token), &connection, now)?;
        let permissions = permissions::read(db, &grant.id)?;
        Ok((grant, permissions))
    })?;
    if grant.renew {
        store.write(|tx| reader::renew(tx, &grant.digest, now))?;
    }
    Ok(reader::Profile {
        id: grant.id,
        name: grant.name,
        role: "reader",
        permissions,
    })
}
