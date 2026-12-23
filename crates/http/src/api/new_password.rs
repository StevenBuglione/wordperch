#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use wordperch_accounts_api::local::{Local as _, NewPassword, OwnProof};
use wordperch_contract::types::{AccountRecoveryCode, NewPasswordRequest};
use wordperch_crypto::tokens::verifier;
use wordperch_store::{Error, now};
use zeroize::Zeroizing;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok};
use super::admin_access::passwords_allowed;
use super::signed_in::{sent_origin, session_token};
use super::support::error;
use crate::Services;

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    finish(Private::After, choose(api, &mut Call { parts, body }).await)
}

enum Shown {
    Password(Zeroizing<String>),
    TrustedDevice(Zeroizing<String>),
}

async fn choose<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let input: NewPasswordRequest = call.json(8_000, "invalid_account_request").await?;
    let password = Zeroizing::new(input.new_password);
    let shown = match (input.password, input.device_secret) {
        (Some(password), None) => Shown::Password(Zeroizing::new(password)),
        (None, Some(secret)) => Shown::TrustedDevice(Zeroizing::new(secret)),
        _ => return Err(Stop::Fail(Error::Failure("invalid_account_request"))),
    };
    let permit = Arc::clone(&api.password_slots)
        .try_acquire_owned()
        .map_err(|_| Stop::Reply(error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited")))?;
    let handle = Arc::clone(api);
    let renewed = api
        .db(move |store| {
            let _permit = permit;
            let (now, session) = (now(), verifier(&token));
            if !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("permission_denied"));
            }
            store.read(|db| S::AccountsLocal::profile(db, Some(&token), now).map(drop))?;
            let proof = match &shown {
                Shown::TrustedDevice(secret) => OwnProof::TrustedDevice(secret),
                Shown::Password(current) => {
                    if !handle.password_attempts.begin(session, now) {
                        return Err(Error::Failure("admin_locked"));
                    }
                    OwnProof::Password(current)
                }
            };
            let request = NewPassword {
                token: &token,
                proof,
                password: &password,
            };
            let renewed = S::AccountsLocal::choose_password(store, request, now);
            if !matches!(renewed, Err(Error::Failure("admin_proof_rejected"))) {
                handle.password_attempts.proved(&session);
            }
            renewed
        })
        .await?;
    for session in &renewed.ended {
        api.study.forget_ended(&renewed.principal, session);
    }
    Ok(ok(&AccountRecoveryCode {
        recovery_code: renewed.recovery_code,
    }))
}
