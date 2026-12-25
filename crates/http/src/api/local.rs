#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::de::DeserializeOwned;
use wordperch_accounts_api::local::{Enrollment, Local as _, NewAccount};
use wordperch_accounts_api::passkeys::{Ceremony, Passkeys as _};
use wordperch_contract::types::{
    AccountEnrollment, AccountFinish, AccountInvitationRequest, AccountLogin, AccountRecovery, AccountRecoveryCode,
};
use wordperch_contract::types::{PasskeyChallenge, PasskeyFinish, PasskeyPassword};
use wordperch_store::{Error, Store, now};
use zeroize::Zeroizing;

use super::account_changes::{self, Change};
use super::sessions::{reader_profile, signed_in_reply};
use super::sign_in::READER_COOKIE;
use super::support::{body, cookie, error, failure, failure_after_private, header, private_json};
use super::{Api, access};
use crate::Services;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Invite,
    Enroll,
    Finish,
    Login,
    Recover,
    Revoke,
    Passkey(Passkey),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Passkey {
    Register,
    Save,
    Challenge,
    Authenticate,
    Clear,
}

fn challenge(ceremony: Ceremony) -> Response {
    private_json(
        StatusCode::OK,
        &PasskeyChallenge {
            ticket: ceremony.ticket,
            options: ceremony.options,
        },
    )
}

fn empty() -> Response {
    let mut response = axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT);
    super::support::private(response.headers_mut());
    response
}

fn passkey<S: Services>(
    api: &Api<S>,
    store: &Store,
    request: &Submitted,
    action: Passkey,
    time: i64,
) -> wordperch_store::Result<Response> {
    let origin = &request.origin;
    let reader = || request.reader.as_deref().ok_or(Error::Failure("sign_in_required"));
    let bytes = request.bytes.as_slice();
    let host = &api.passkeys;
    match action {
        Passkey::Challenge => host.challenge(origin, time).map(challenge),
        Passkey::Register | Passkey::Clear => {
            let password = Zeroizing::new(input::<PasskeyPassword>(bytes)?.password);
            if matches!(action, Passkey::Register) {
                host.register(store, origin, reader()?, &password, time).map(challenge)
            } else {
                host.clear(store, reader()?, &password, time)?;
                Ok(empty())
            }
        }
        Passkey::Save | Passkey::Authenticate => {
            let PasskeyFinish { ticket, credential } = input(bytes)?;
            let proof = wordperch_accounts_api::passkeys::Proof {
                ticket: &ticket,
                credential,
            };
            if matches!(action, Passkey::Save) {
                host.save(store, origin, reader()?, proof, time)?;
                Ok(empty())
            } else {
                let token = host.authenticate(store, origin, proof, time)?;
                let profile = reader_profile::<S>(store, &token, time)?;
                Ok(signed_in_reply(api, &token, &profile, origin))
            }
        }
    }
}

fn input<T: DeserializeOwned>(bytes: &[u8]) -> wordperch_store::Result<T> {
    serde_json::from_slice(bytes).map_err(|_| Error::Failure("invalid_account_request"))
}

fn finish<S: Services>(
    api: &Api<S>,
    store: &Store,
    request: &Submitted,
    time: i64,
) -> wordperch_store::Result<Response> {
    let data: AccountFinish = input(&request.bytes)?;
    let password = Zeroizing::new(data.password);
    let token = request.reader.as_deref().ok_or(Error::Failure("sign_in_required"))?;
    let account = NewAccount {
        token,
        username: &data.username,
        password: &password,
    };
    let recovery_code = S::AccountsLocal::finish(store, account, time)?;
    let answer = AccountRecoveryCode { recovery_code };
    Ok(signed_in_reply(api, token, &answer, &request.origin))
}

fn invite<S: Services>(
    api: &Arc<Api<S>>,
    store: &Store,
    request: &Submitted,
    time: i64,
) -> wordperch_store::Result<Response> {
    let data: AccountInvitationRequest = input(&request.bytes)?;
    let reader = data.reader_id.as_deref();
    let (invitation, told) = store.write(|tx| {
        let replaces = reader
            .map(|reader| S::AccountsLocal::enrolled(tx, reader))
            .transpose()?
            .unwrap_or_default();
        let invitation =
            S::AccountsLocal::invite(tx, request.admitted.opened(), data.username.as_deref(), reader, time)?;
        let told = reader
            .map(|reader| {
                account_changes::tell::<S>(tx, &request.admitted, reader, &Change::SignInCode { replaces }, time)
            })
            .transpose()?;
        Ok::<_, Error>((invitation, told))
    })?;
    if let Some(told) = told {
        told.deliver(api);
    }
    Ok(private_json(StatusCode::OK, &invitation))
}

fn execute<S: Services>(
    api: &Arc<Api<S>>,
    store: &Store,
    request: &Submitted,
    route: Route,
) -> wordperch_store::Result<Response> {
    let time = now();
    let reader = request.reader.as_deref();
    let bytes = request.bytes.as_slice();
    match route {
        Route::Passkey(action) => passkey(api, store, request, action, time),
        Route::Invite => invite(api, store, request, time),
        Route::Enroll => {
            let data: AccountEnrollment = input(bytes)?;
            let password = Zeroizing::new(data.password);
            let invitation = Zeroizing::new(data.invitation);
            let answer = S::AccountsLocal::enroll(
                store,
                Enrollment {
                    username: &data.username,
                    password: &password,
                    invitation: &invitation,
                    reader_session: reader,
                },
                time,
            )?;
            Ok(signed_in_reply(
                api,
                &answer.token,
                &AccountRecoveryCode {
                    recovery_code: answer.recovery_code,
                },
                &request.origin,
            ))
        }
        Route::Finish => finish(api, store, request, time),
        Route::Login => {
            let data: AccountLogin = input(bytes)?;
            let password = Zeroizing::new(data.password);
            let token = S::AccountsLocal::login(store, &data.username, &password, time)?;
            let profile = reader_profile::<S>(store, &token, time)?;
            Ok(signed_in_reply(api, &token, &profile, &request.origin))
        }
        Route::Recover => {
            let data: AccountRecovery = input(bytes)?;
            let password = Zeroizing::new(data.password);
            let code = Zeroizing::new(data.recovery_code);
            let recovery_code = S::AccountsLocal::recover(store, &data.username, &code, &password, time)?;
            Ok(private_json(StatusCode::OK, &AccountRecoveryCode { recovery_code }))
        }
        Route::Revoke => {
            let token = reader.ok_or(Error::Failure("sign_in_required"))?;
            let id = store.write(|tx| S::AccountsLocal::revoke(tx, token, time))?;
            api.invalidate_study(&id, token);
            api.live.all_ended(&id);
            Ok(super::sessions::cleared(api, &request.origin))
        }
    }
}

struct Submitted {
    origin: String,
    admitted: access::Admitted,
    reader: Option<String>,
    bytes: Zeroizing<Vec<u8>>,
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let Some(origin) = header(request.headers(), header::ORIGIN).filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let admitted = match access::of_request(&request) {
        Ok(admitted) => admitted.clone(),
        Err(e) => return failure(&e),
    };
    let reader = cookie(request.headers(), READER_COOKIE).map(str::to_owned);
    let sent = if matches!(route, Route::Revoke | Route::Passkey(Passkey::Challenge)) {
        Vec::new()
    } else {
        let limit = if matches!(route, Route::Passkey(Passkey::Save | Passkey::Authenticate)) {
            65536
        } else {
            8192
        };
        match body(request, limit).await {
            Ok(bytes) => bytes,
            Err(reply) => return reply,
        }
    };
    let submitted = Submitted {
        origin,
        admitted,
        reader,
        bytes: Zeroizing::new(sent),
    };
    let handle = Arc::clone(api);
    let permit = if matches!(
        route,
        Route::Login
            | Route::Recover
            | Route::Enroll
            | Route::Finish
            | Route::Passkey(Passkey::Register | Passkey::Clear)
    ) {
        let Ok(permit) = Arc::clone(&api.password_slots).try_acquire_owned() else {
            return error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited");
        };
        Some(permit)
    } else {
        None
    };
    api.db(move |store| {
        let _permit = permit;
        execute(&handle, store, &submitted, route)
    })
    .await
    .unwrap_or_else(|e| failure_after_private(&e))
}
