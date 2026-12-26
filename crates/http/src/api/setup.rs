use std::sync::Arc;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_accounts_api::owner::Owner as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts_api::owner::{Claim, Stay};
use wordperch_contract::types::{SetupStatus, SetupStatusState};
use wordperch_core::utf16;

use super::Api;
use super::account_changes;
use super::signed_in::session_token;
use super::support::{Cookie, body, cookie_first, error, failure, private_json, text};
use crate::Services;

pub(super) async fn status<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Request> {
    let claimed = api
        .db(|store| store.read(|db| Ok(S::AccountsOwner::name(db)?.is_some())))
        .await;
    Ok(match claimed {
        Ok(claimed) => private_json(
            StatusCode::OK,
            &SetupStatus {
                state: if claimed {
                    SetupStatusState::OwnerExists
                } else {
                    SetupStatusState::ClaimRequired
                },
                code_command: api
                    .config
                    .upkeep
                    .program
                    .map(|program| format!("{program} admin {}", if claimed { "recover" } else { "claim" })),
            },
        ),
        Err(e) => failure(&e),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    code: String,
    name: String,
    #[serde(default)]
    remember: Option<bool>,
}

pub(super) async fn claim<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let (parts, sent) = request.into_parts();
    let reader = session_token::<S>(&parts).ok();
    let bytes = match body(Request::from_parts(parts, sent), 2048).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    let parsed: ClaimRequest = match text(&bytes).map(serde_json::from_str) {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(_)) => return error(StatusCode::BAD_REQUEST, "invalid_claim_request"),
        Err(reply) => return reply,
    };
    let name = utf16::trim(&parsed.name).to_owned();
    let length = utf16::utf16_len(&name);
    if !S::Accounts::token_shaped(&parsed.code)
        || !(1..=80).contains(&length)
        || name.chars().any(utf16::is_iso_control)
    {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_claim_request");
    }
    let code = parsed.code;
    let stay = if parsed.remember.unwrap_or_default() {
        Stay::Remembered
    } else {
        Stay::Brief
    };
    let result = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                let redeemer = S::AccountsAdminTrust::redeemer(tx, reader.as_deref(), now)?;
                let admins = S::AccountsAdminTrust::linked_accounts(tx)?;
                let claim = S::AccountsOwner::claim(tx, &code, &name, stay, now)?;
                let told = if matches!(claim, Claim::Success(_)) {
                    account_changes::every_admin_ended::<S>(tx, &admins, now)?
                } else {
                    Vec::new()
                };
                Ok((claim, redeemer, told))
            })
        })
        .await;
    match result {
        Ok((Claim::Success(session), redeemer, told)) => {
            for told in told {
                told.deliver(api);
            }
            api.redeemed.replace(
                wordperch_crypto::tokens::verifier(&session),
                redeemer,
                wordperch_store::now(),
            );
            let reply = private_json(StatusCode::CREATED, &serde_json::json!({ "state": "owner_ready" }));
            let cookie = Cookie {
                name: super::access::OWNER_COOKIE,
                value: &session,
                max_age: stay.seconds(),
                expires_epoch: false,
                path: api.cookie_path(),
                secure: origin.starts_with("https:"),
                same_site: "Strict",
            };
            cookie_first(reply, &cookie)
        }
        Ok((Claim::Invalid, ..)) => error(StatusCode::UNAUTHORIZED, "claim_invalid_or_expired"),
        Ok((Claim::Unavailable, ..)) => error(StatusCode::CONFLICT, "owner_exists"),
        Ok((Claim::RateLimited, ..)) => error(StatusCode::TOO_MANY_REQUESTS, "issue_new_claim_code"),
        Err(e) => failure(&e),
    }
}
