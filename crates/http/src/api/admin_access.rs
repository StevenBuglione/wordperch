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
    Opened, Proof, Trusted,
};
use wordperch_accounts_api::devices::Described;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::passkeys::{self, Passkeys as _};
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_contract::types::{
    AdminAccess, AdminAccountCreated, AdminAccountRequest, AdminApproval, AdminApprovalFinish, AdminApprovalRequest,
    AdminApprovalRequests, AdminApprovalStatus, AdminDecision, AdminDecisionChoice, AdminDeviceSecret,
    AdminOpenRequest, AdminTrustRequest, PasskeyChallenge, PasskeyFinish, TrustedAdminDevice, TrustedAdminDevices,
};
use wordperch_crypto::tokens::verifier;
use wordperch_notify_api::push::{Device, Message, Push as _};
use wordperch_permissions_api::Permission;
use wordperch_store::{Error, Store, now};
use zeroize::Zeroizing;

use super::access::OWNER_COOKIE;
use super::account::{Call, Private, Stop, finish as finished, no_content, ok};
use super::sessions::signed_in_reply;
use super::signed_in::{Notice, device_words, kind, sent_origin, session_token};
use super::support::{Cookie, cookie_first, error};
use super::{Api, access};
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
    let owner = access::of(parts)?.opened().map(str::to_owned);
    let open = access::of(parts)?.may::<S>(Permission::ManageServer);
    let handle = Arc::clone(api);
    let shown = api
        .db(move |store| {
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
                let unclaimed = S::AccountsAdminTrust::account(db)?.is_none();
                let can_link = open && !trusted && (linked || unclaimed);
                Ok(AdminAccess {
                    linked,
                    trusted,
                    open,
                    can_link,
                    after_code: Some(can_link && entered_here(&handle, owner.as_deref(), &token, now)),
                    unclaimed: Some(unclaimed),
                    appointed_until,
                    can_ask,
                    password,
                    passkey,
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
    Ok(api
        .db(move |store| {
            let _permit = permit;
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
    let token = token.to_owned();
    Ok(api
        .db(move |store| {
            let _permit = permit;
            S::AccountsAdminTrust::confirm_password(store, Some(&token), &password, now())
        })
        .await?)
}

pub(super) fn password_guards<S: Services>(store: &Store, token: &str) -> wordperch_store::Result<bool> {
    let access = match store.read(|db| S::AccountsAdminTrust::access(db, Some(token), now())) {
        Err(Error::Failure("permission_denied")) => return Ok(true),
        found => found?,
    };
    Ok(access.password && !access.trusted)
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
            if !access.trusted {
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

fn notices<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    token: &str,
    now: i64,
) -> wordperch_store::Result<Vec<(Message, Vec<Device>)>> {
    use wordperch_accounts_api::devices::Devices as _;
    let asker = S::AccountsStanding::person(tx, Caller::App(token), now)?.ok_or(Error::Failure("sign_in_required"))?;
    let name = S::AccountsOwnerReaders::name(tx, &asker.id)?.unwrap_or_default();
    let device = S::AccountsDevices::list(tx, &asker.id, Some(&verifier(token)), now)?
        .into_iter()
        .find(|device| device.current)
        .ok_or(Error::Failure("sign_in_required"))?;
    let named = device_words(&Described {
        kind: device.kind,
        name: device.name,
    });
    let mut told: Vec<(Notice, Vec<Device>)> = Vec::new();
    for (principal, session) in S::AccountsAdminTrust::approvers(tx, now)? {
        let reached = S::NotifyPush::on_session(tx, &session)?;
        if let Some((_, devices)) = told.iter_mut().find(|(notice, _)| notice.principal == principal) {
            devices.extend(reached);
            continue;
        }
        let own = principal == asker.id;
        let whose = if own { String::new() } else { format!("{name}: ") };
        let notice = Notice {
            principal,
            about: "admin",
            device: device.id.clone(),
            title: if own { "Is this you?" } else { "Another admin needs you" },
            body: format!(
                "{whose}{named} asked to open Your server. Open WordPerch on a phone that already can, within five \
                 minutes, to answer."
            ),
        };
        notice.post::<S>(tx, now)?;
        told.push((notice, reached.into_iter().collect()));
    }
    Ok(told
        .into_iter()
        .map(|(notice, devices)| (notice.message(now), devices))
        .collect())
}

async fn ask<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let token = session_token::<S>(parts)?;
    let (asked, telling) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let earlier = S::AccountsAdminTrust::access(tx, Some(&token), now)?.approval;
                let asked = S::AccountsAdminTrust::ask(tx, Some(&token), now)?;
                if earlier.is_some_and(|earlier| earlier.id == asked.id) {
                    return Ok((asked, Vec::new()));
                }
                Ok((asked, notices::<S>(tx, &token, now)?))
            })
        })
        .await?;
    for (message, devices) in telling {
        super::push::tell(api, devices, message);
    }
    Ok(ok(&approval(asked)))
}

async fn finish<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let input: AdminApprovalFinish = call.json(1_000, INVALID).await?;
    let device_secret = api
        .db(move |store| {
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
    let ended = api
        .db(move |store| {
            let decision = if sign_out { Decision::SignOut } else { Decision::Refuse };
            S::AccountsAdminTrust::decide(store, Some(&token), &id, decision, now())
        })
        .await?;
    if let Some(ended) = ended {
        api.study.forget_ended(&ended.principal, &ended.session);
    }
    Ok(no_content())
}

async fn link<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let owner = access::of(&call.parts)?.opened().map(str::to_owned);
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
    let device_secret = api
        .db(move |store| {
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
    let owner = access::of(&call.parts)?.opened().map(str::to_owned);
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
    let token = session_token::<S>(parts)?;
    let by_code = access::of(parts)?.by_server_code();
    api.db(move |store| store.write(|tx| S::AccountsAdminTrust::step_down(tx, Some(&token), by_code, now())))
        .await?;
    Ok(no_content())
}

fn admin_here<S: Services>(parts: &Parts) -> Result<Option<String>, Stop> {
    let who = access::of(parts)?;
    let admin = who.may::<S>(Permission::OpenAdministration);
    Ok(who.who().id().filter(|_| admin).map(str::to_owned))
}

pub(super) async fn trusted<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Option<Vec<Trusted>>, Stop> {
    let Some(token) = session_token::<S>(parts)
        .ok()
        .filter(|_| admin_here::<S>(parts).is_ok_and(|me| me.is_some()))
    else {
        return Ok(None);
    };
    Ok(Some(
        api.db(move |store| store.read(|db| S::AccountsAdminTrust::trusted(db, Some(&token), now())))
            .await?,
    ))
}

async fn trusted_devices<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let me = admin_here::<S>(parts)?;
    let trusted = trusted(api, parts).await?.unwrap_or_default();
    let account = api
        .db(move |store| {
            store.read(|db| match &me {
                Some(me) => S::AccountsOwnerReaders::name(db, me),
                None => S::AccountsAdminTrust::account(db),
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
    let token = session_token::<S>(parts)?;
    api.db(move |store| store.write(|tx| S::AccountsAdminTrust::distrust(tx, Some(&token), &id, now())))
        .await?;
    Ok(no_content())
}
