//! Setup status and the owner's claim (Kotlin `install/SetupRoutes.kt`).

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts::owner::{self, Claim};
use wordperch_domain::kotlin;

use super::Api;
use super::support::{Cookie, body, error, failure, private_json, text};

/// `GET /api/v2/setup/status`.
pub(super) async fn status(api: &Arc<Api>) -> Result<Response, Request> {
    let claimed = api.db(|store| store.read(|db| Ok(owner::name(db)?.is_some()))).await;
    Ok(match claimed {
        Ok(claimed) => private_json(
            StatusCode::OK,
            &serde_json::json!({ "state": if claimed { "owner_exists" } else { "claim_required" } }),
        ),
        Err(e) => failure(&e),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    code: String,
    name: String,
}

/// `POST /api/v2/setup/claim`: the first owner, or a recovery, with a code from the command line.
pub(super) async fn claim(api: &Arc<Api>, request: Request) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let bytes = match body(request, 2048).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    let parsed: ClaimRequest = match text(&bytes).map(serde_json::from_str) {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(_)) => return error(StatusCode::BAD_REQUEST, "invalid_claim_request"),
        Err(reply) => return reply,
    };
    let name = kotlin::trim(&parsed.name).to_owned();
    let length = kotlin::utf16_len(&name);
    if !wordperch_accounts::token_shaped(&parsed.code)
        || !(1..=80).contains(&length)
        || name.chars().any(kotlin::is_iso_control)
    {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_claim_request");
    }
    let code = parsed.code;
    let result = api
        .db(move |store| store.write(|tx| owner::claim(tx, &code, &name, wordperch_accounts::now())))
        .await;
    match result {
        Ok(Claim::Success(session)) => {
            let mut reply = private_json(StatusCode::CREATED, &serde_json::json!({ "state": "owner_ready" }));
            let cookie = Cookie {
                name: "wordperch-owner",
                value: &session,
                max_age: owner::SESSION_SECONDS,
                expires_epoch: false,
                path: api.cookie_path(),
                secure: origin.starts_with("https:"),
                same_site: "Strict",
            };
            reply.headers_mut().insert(header::SET_COOKIE, cookie.header());
            // Ktor writes the cookie before the private headers.
            let headers = std::mem::take(reply.headers_mut());
            let order = [
                header::SET_COOKIE,
                header::CACHE_CONTROL,
                header::X_CONTENT_TYPE_OPTIONS,
                header::CONTENT_TYPE,
            ];
            for name in order {
                for value in headers.get_all(&name) {
                    reply.headers_mut().append(name.clone(), value.clone());
                }
            }
            reply
        }
        Ok(Claim::Invalid) => error(StatusCode::UNAUTHORIZED, "claim_invalid_or_expired"),
        Ok(Claim::Unavailable) => error(StatusCode::CONFLICT, "owner_exists"),
        Ok(Claim::RateLimited) => error(StatusCode::TOO_MANY_REQUESTS, "issue_new_claim_code"),
        Err(e) => failure(&e),
    }
}
