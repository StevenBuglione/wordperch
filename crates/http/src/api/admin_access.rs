#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_accounts_api::admin_trust::{
    self, Access, AdminTrust as _, Approval, ApprovalState, Decision, NewAdminGrounds, NewAdminRequest, OPEN_SECONDS,
    Opened, Proof,
};
use wordperch_accounts_api::devices::Described;
use wordperch_accounts_api::identity::Identity as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::passkeys::{self, Passkeys as _};
use wordperch_contract::types::{
    AdminAccess, AdminAccountCreated, AdminAccountRequest, AdminApproval, AdminApprovalFinish, AdminApprovalRequest,
    AdminApprovalRequests, AdminApprovalStatus, AdminDecision, AdminDecisionChoice, AdminDeviceSecret,
    AdminOpenRequest, AdminTrustRequest, PasskeyChallenge, PasskeyFinish, TrustedAdminDevice, TrustedAdminDevices,
};
use wordperch_crypto::tokens::verifier;
use wordperch_notify_api::push::Push as _;
use wordperch_store::{Error, Store, now};
use zeroize::Zeroizing;

use super::Api;
use super::account::{Call, Private, Stop, finish as finished, no_content, ok, owner_session};
use super::admission::signed_in_reply;
use super::sign_in::OWNER_COOKIE;
use super::signed_in::{Notice, device_words, kind, sent_origin, session_token};
use super::support::{Cookie, cookie, cookie_first, error};
use crate::Services;

const INVALID: &str = "invalid_account_request";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Access,
    Account,
    Open,
    PasskeyChallenge,
    PasskeyOpen,
    Ask,
    Finish,
    Requests,
    Answer(String),
    Link,
    Unlink,
    Trusted,
    Distrust(String),
}

impl Route {
    pub(super) const fn proves(&self) -> bool {
        matches!(
            self,
            Self::Account
                | Self::Open
                | Self::PasskeyChallenge
                | Self::PasskeyOpen
                | Self::Ask
                | Self::Finish
                | Self::Answer(_)
                | Self::Link
        )
    }
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    Some(match (method, local) {
        (&Method::GET, "me/admin") => Route::Access,
        (&Method::POST, "me/admin/account") => Route::Account,
        (&Method::POST, "me/admin/open") => Route::Open,
        (&Method::POST, "me/admin/passkey/challenge") => Route::PasskeyChallenge,
        (&Method::POST, "me/admin/passkey/open") => Route::PasskeyOpen,
        (&Method::POST, "me/admin/request") => Route::Ask,
        (&Method::POST, "me/admin/request/finish") => Route::Finish,
        (&Method::GET, "me/admin/requests") => Route::Requests,
        (&Method::POST, "admin/link") => Route::Link,
        (&Method::DELETE, "admin/link") => Route::Unlink,
        (&Method::GET, "admin/trusted-devices") => Route::Trusted,
        (&Method::POST, _) => Route::Answer(super::segment(local.strip_prefix("me/admin/requests/")?)?),
        (&Method::DELETE, _) => Route::Distrust(super::segment(local.strip_prefix("admin/trusted-devices/")?)?),
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Access => access(api, &call.parts).await,
        Route::Account => account(api, &mut call).await,
        Route::Open => open(api, &mut call).await,
        Route::PasskeyChallenge => passkey_challenge(api, &call.parts).await,
        Route::PasskeyOpen => passkey_open(api, &mut call).await,
        Route::Ask => ask(api, &call.parts).await,
        Route::Finish => finish(api, &mut call).await,
        Route::Requests => requests(api, &call.parts).await,
        Route::Answer(id) => answer(api, &mut call, id).await,
        Route::Link => link(api, &mut call).await,
        Route::Unlink => unlink(api, &call.parts).await,
        Route::Trusted => trusted_devices(api, &call.parts).await,
        Route::Distrust(id) => distrust(api, &call.parts, id).await,
    };
    finished(Private::After, result)
}

fn owner_cookie(parts: &Parts) -> Option<String> {
    cookie(&parts.headers, OWNER_COOKIE).map(str::to_owned)
}

pub(super) fn passwords_allowed<S: Services>(api: &Api<S>, store: &Store) -> wordperch_store::Result<bool> {
    let key = api.installation_key();
    store.read(|db| S::AccountsIdentity::password_sign_in(db, &api.config.identity, key.as_deref()))
}

fn approval(approval: Approval) -> AdminApproval {
    AdminApproval {
        id: approval.id,
        state: match approval.state {
            ApprovalState::Waiting => AdminApprovalStatus::Waiting,
            ApprovalState::Approved => AdminApprovalStatus::Approved,
            ApprovalState::Refused => AdminApprovalStatus::Refused,
        },
        requested_at: approval.requested_at,
        expires_at: approval.expires_at,
    }
}

async fn access<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = session_token::<S>(parts)?;
    let owner = owner_cookie(parts);
    let handle = Arc::clone(api);
    let shown = api
        .db(move |store| {
            let passwords = passwords_allowed(&handle, store)?;
            store.read(|db| {
                let now = now();
                let Access {
                    linked,
                    trusted,
                    password,
                    passkey,
                    device_secret,
                    can_ask,
                    approval: asked,
                    appointed_until,
                } = S::AccountsAdminTrust::access(db, Some(&token), now)?;
                let open = S::AccountsOwner::for_session(db, owner.as_deref(), now)?.is_some();
                let unclaimed = S::AccountsAdminTrust::account(db)?.is_none();
                let can_link = open && !trusted && (linked || unclaimed);
                Ok(AdminAccess {
                    linked,
                    trusted,
                    open,
                    can_link,
                    after_code: Some(can_link && entered_here(&handle, owner.as_deref(), &token, now)),
                    unclaimed: Some(unclaimed),
                    appointed_until: appointed_until.filter(|_| passwords),
                    can_ask,
                    password: password && passwords,
                    passkey: passkey && passwords,
                    device_secret,
                    approval: asked.map(approval),
                })
            })
        })
        .await?;
    Ok(ok(&shown))
}

fn entered_here<S: Services>(api: &Api<S>, owner: Option<&str>, token: &str, now: i64) -> bool {
    owner.is_some_and(|owner| api.redeemed.waits(&verifier(owner), &verifier(token), now))
}

fn by_code<S: Services>(api: &Api<S>, owner: Option<&str>, token: &str) -> Result<passkeys::Confirmed, Stop> {
    owner
        .and_then(|owner| api.redeemed.take(&verifier(owner), &verifier(token), now()))
        .ok_or(Stop::Fail(Error::Failure("admin_code_needed")))
}

enum Shown {
    Password(Zeroizing<String>),
    DeviceSecret(Zeroizing<String>),
}

impl Shown {
    fn of(password: Option<String>, secret: Option<String>) -> Result<Self, Stop> {
        match (password, secret) {
            (Some(password), None) => Ok(Self::Password(Zeroizing::new(password))),
            (None, Some(secret)) => Ok(Self::DeviceSecret(Zeroizing::new(secret))),
            _ => Err(Stop::Fail(Error::Failure(INVALID))),
        }
    }

    fn proof(&self) -> Proof<'_> {
        match self {
            Self::Password(password) => Proof::Password(password),
            Self::DeviceSecret(secret) => Proof::DeviceSecret(secret),
        }
    }
}

async fn proven<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    shown: Shown,
    then: impl FnOnce(&Store, Proof<'_>) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let by_password = matches!(shown, Shown::Password(_));
    let permit = if by_password {
        let permit = Arc::clone(&api.password_slots)
            .try_acquire_owned()
            .map_err(|_| Stop::Reply(error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited")))?;
        Some(permit)
    } else {
        None
    };
    let handle = Arc::clone(api);
    Ok(api
        .db(move |store| {
            let _permit = permit;
            if by_password && !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("permission_denied"));
            }
            then(store, shown.proof())
        })
        .await?)
}

pub(super) async fn confirmed<S: Services>(
    api: &Arc<Api<S>>,
    token: &str,
    password: Zeroizing<String>,
) -> Result<passkeys::Confirmed, Stop> {
    let permit = Arc::clone(&api.password_slots)
        .try_acquire_owned()
        .map_err(|_| Stop::Reply(error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited")))?;
    let (handle, token) = (Arc::clone(api), token.to_owned());
    Ok(api
        .db(move |store| {
            let _permit = permit;
            if !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("admin_needs_password"));
            }
            S::AccountsAdminTrust::confirm_password(store, Some(&token), &password, now())
        })
        .await?)
}

pub(super) fn password_guards<S: Services>(api: &Api<S>, store: &Store, token: &str) -> wordperch_store::Result<bool> {
    let access = match store.read(|db| S::AccountsAdminTrust::access(db, Some(token), now())) {
        Err(Error::Failure("permission_denied")) => return Ok(true),
        found => found?,
    };
    Ok(access.password && !access.trusted && passwords_allowed(api, store)?)
}

fn opened<S: Services>(api: &Api<S>, origin: &str, opened: &Opened) -> Response {
    let reply = ok(&AdminDeviceSecret {
        device_secret: opened.device_secret.clone(),
    });
    let cookie = Cookie {
        name: OWNER_COOKIE,
        value: &opened.session,
        max_age: OPEN_SECONDS,
        expires_epoch: false,
        path: api.cookie_path(),
        secure: origin.starts_with("https:"),
        same_site: "Strict",
    };
    cookie_first(reply, &cookie)
}

async fn open<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let origin = sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let input: AdminOpenRequest = call.json(4_000, INVALID).await?;
    let renew = input.new_device_secret.unwrap_or_default();
    let shown = Shown::of(input.password, input.device_secret)?;
    let session = proven(api, shown, move |store, proof| {
        S::AccountsAdminTrust::open(store, Some(&token), proof, renew, now())
    })
    .await?;
    Ok(opened(api, &origin, &session))
}

async fn passkey_challenge<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let origin = sent_origin(api, parts)?;
    let token = session_token::<S>(parts)?;
    let handle = Arc::clone(api);
    let ceremony = api
        .db(move |store| {
            let now = now();
            let access = store.read(|db| S::AccountsAdminTrust::access(db, Some(&token), now))?;
            if !access.trusted || !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("permission_denied"));
            }
            handle.passkeys.confirm_challenge(store, &origin, &token, now)
        })
        .await?;
    Ok(ok(&PasskeyChallenge {
        ticket: ceremony.ticket,
        options: ceremony.options,
    }))
}

async fn passkey_open<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let origin = sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let PasskeyFinish { ticket, credential } = call.json(65_536, INVALID).await?;
    let (handle, at) = (Arc::clone(api), origin.clone());
    let session = api
        .db(move |store| {
            if !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("permission_denied"));
            }
            let now = now();
            let proof = passkeys::Proof {
                ticket: &ticket,
                credential,
            };
            let confirmed = handle.passkeys.confirm(store, &at, &token, proof, now)?;
            S::AccountsAdminTrust::open(store, Some(&token), Proof::Passkey(&confirmed), false, now)
        })
        .await?;
    Ok(opened(api, &origin, &session))
}

async fn ask<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    use wordperch_accounts_api::devices::Devices as _;
    sent_origin(api, parts)?;
    let token = session_token::<S>(parts)?;
    let (asked, telling) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let earlier = S::AccountsAdminTrust::access(tx, Some(&token), now)?.approval;
                let asked = S::AccountsAdminTrust::ask(tx, Some(&token), now)?;
                if earlier.is_some_and(|earlier| earlier.id == asked.id) {
                    return Ok((asked, None));
                }
                let session = verifier(&token);
                let approvers = S::AccountsAdminTrust::approvers(tx, now)?;
                let mut telling = None;
                if let Some((principal, _)) = approvers.first() {
                    let device = S::AccountsDevices::list(tx, principal, Some(&session), now)?
                        .into_iter()
                        .find(|device| device.current)
                        .ok_or(Error::Failure("sign_in_required"))?;
                    let named = device_words(&Described {
                        kind: device.kind,
                        name: device.name,
                    });
                    let notice = Notice {
                        principal: principal.clone(),
                        about: "admin",
                        device: device.id,
                        title: "Is this you?",
                        body: format!(
                            "{named} asked to open Your server. Open WordPerch on a phone that already can, within five \
                             minutes, to answer."
                        ),
                    };
                    notice.post::<S>(tx, now)?;
                    let reached: Vec<_> = approvers
                        .iter()
                        .map(|(_, approver)| S::NotifyPush::on_session(tx, approver))
                        .collect::<Result<_, _>>()?;
                    telling = Some((notice.message(now), reached.into_iter().flatten().collect()));
                }
                Ok((asked, telling))
            })
        })
        .await?;
    if let Some((message, devices)) = telling {
        super::push::tell(api, devices, message);
    }
    Ok(ok(&approval(asked)))
}

fn secret_allowed<S: Services>(api: &Api<S>, store: &Store, with_secret: bool) -> wordperch_store::Result<()> {
    if with_secret || passwords_allowed(api, store)? {
        Ok(())
    } else {
        Err(Error::Failure("admin_needs_password"))
    }
}

async fn finish<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let input: AdminApprovalFinish = call.json(1_000, INVALID).await?;
    let handle = Arc::clone(api);
    let device_secret = api
        .db(move |store| {
            secret_allowed(&handle, store, input.device_secret)?;
            store.write(|tx| S::AccountsAdminTrust::finish(tx, Some(&token), &input.id, input.device_secret, now()))
        })
        .await?;
    Ok(ok(&AdminDeviceSecret { device_secret }))
}

async fn requests<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = session_token::<S>(parts)?;
    let requests = api
        .db(move |store| store.read(|db| S::AccountsAdminTrust::waiting(db, Some(&token), now())))
        .await?
        .into_iter()
        .map(|asked: admin_trust::Waiting| AdminApprovalRequest {
            id: asked.id,
            device: asked.device,
            kind: kind(asked.kind),
            account: asked.account,
            requested_at: asked.requested_at,
            expires_at: asked.expires_at,
        })
        .collect();
    Ok(ok(&AdminApprovalRequests { requests }))
}

async fn answer<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let AdminDecision {
        decision,
        password,
        device_secret,
    } = call.json(4_000, INVALID).await?;
    let sign_out = match decision {
        AdminDecisionChoice::Approve => {
            let shown = Shown::of(password, device_secret)?;
            proven(api, shown, move |store, proof| {
                S::AccountsAdminTrust::decide(store, Some(&token), &id, Decision::Approve(proof), now())
            })
            .await?;
            return Ok(no_content());
        }
        AdminDecisionChoice::Refuse => false,
        AdminDecisionChoice::SignOut => true,
    };
    let (reader, ended) = api
        .db(move |store| {
            let decision = if sign_out { Decision::SignOut } else { Decision::Refuse };
            let ended = S::AccountsAdminTrust::decide(store, Some(&token), &id, decision, now())?;
            let reader = store.read(S::AccountsAdminTrust::linked_accounts)?;
            Ok((reader, ended))
        })
        .await?;
    if let (Some(session), Some(reader)) = (ended, reader.first()) {
        api.study.forget_ended(reader, &session);
    }
    Ok(no_content())
}

async fn link<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let owner = owner_cookie(&call.parts);
    owner_session(api, &call.parts).await?;
    let AdminTrustRequest {
        password,
        after_code,
        device_secret: with_secret,
    } = call.json(4_000, INVALID).await?;
    let confirmed = match (password, after_code.unwrap_or_default()) {
        (Some(password), false) => confirmed(api, &token, Zeroizing::new(password)).await?,
        (None, true) => by_code(api, owner.as_deref(), &token)?,
        _ => return Err(Stop::Fail(Error::Failure(INVALID))),
    };
    let handle = Arc::clone(api);
    let device_secret = api
        .db(move |store| {
            secret_allowed(&handle, store, with_secret)?;
            store.write(|tx| {
                S::AccountsAdminTrust::link(tx, owner.as_deref(), Some(&token), &confirmed, with_secret, now())
            })
        })
        .await?;
    Ok(ok(&AdminDeviceSecret { device_secret }))
}

async fn account<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let origin = sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let owner = owner_cookie(&call.parts);
    let AdminAccountRequest {
        username,
        password,
        after_code,
        device_secret: with_secret,
    } = call.json(4_000, INVALID).await?;
    let password = Zeroizing::new(password);
    let after_code = after_code.unwrap_or_default();
    let permit = Arc::clone(&api.password_slots)
        .try_acquire_owned()
        .map_err(|_| Stop::Reply(error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited")))?;
    let (handle, session) = (Arc::clone(api), token.clone());
    let made = api
        .db(move |store| {
            let _permit = permit;
            let now = now();
            if !passwords_allowed(&handle, store)? {
                return Err(Error::Failure("permission_denied"));
            }
            let confirmed = if after_code {
                let here = entered_here(&handle, owner.as_deref(), &session, now);
                let reader = store.read(|db| S::AccountsAdminTrust::redeemer(db, Some(&session), now))?;
                Some(reader.filter(|_| here).ok_or(Error::Failure("admin_code_needed"))?)
            } else {
                None
            };
            let grounds = confirmed
                .as_ref()
                .map_or(NewAdminGrounds::Appointed, |confirmed| NewAdminGrounds::Code {
                    owner: owner.as_deref(),
                    confirmed,
                });
            let request = NewAdminRequest {
                token: &session,
                grounds,
                username: &username,
                password: &password,
                with_secret,
            };
            let made = S::AccountsAdminTrust::begin(store, request, now)?;
            if let (true, Some(owner)) = (after_code, owner.as_deref()) {
                drop(handle.redeemed.take(&verifier(owner), &verifier(&session), now));
            }
            Ok(made)
        })
        .await?;
    let created = AdminAccountCreated {
        recovery_code: made.recovery_code,
        device_secret: made.device_secret,
    };
    Ok(signed_in_reply(api, &token, &created, &origin))
}

async fn unlink<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    owner_session(api, parts).await?;
    api.db(|store| store.write(|tx| S::AccountsAdminTrust::unlink(tx, now())))
        .await?;
    Ok(no_content())
}

async fn trusted_devices<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner_session(api, parts).await?;
    let token = session_token::<S>(parts).ok();
    let (account, trusted) = api
        .db(move |store| {
            store.read(|db| {
                Ok((
                    S::AccountsAdminTrust::account(db)?,
                    S::AccountsAdminTrust::trusted(db, token.as_deref(), now())?,
                ))
            })
        })
        .await?;
    let devices = trusted
        .into_iter()
        .map(|device| TrustedAdminDevice {
            id: device.id,
            name: device.name,
            kind: kind(device.kind),
            trusted_at: device.trusted_at,
            last_active_at: device.last_active_at,
            current: device.current,
        })
        .collect();
    Ok(ok(&TrustedAdminDevices { account, devices }))
}

async fn distrust<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    owner_session(api, parts).await?;
    api.db(move |store| store.write(|tx| S::AccountsAdminTrust::distrust(tx, &id, now())))
        .await?;
    Ok(no_content())
}
