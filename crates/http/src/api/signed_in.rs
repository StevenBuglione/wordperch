#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(super) mod tests;

mod left;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::devices::{
    ACTIVE_SECONDS, Agent, Arrival, Described, Devices as _, Kind, Session, SignedIn,
};
use wordperch_accounts_api::local::Local as _;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_accounts_api::reader::{Grant, Reader as _};
use wordperch_contract::types::{
    DeviceName, HouseholdDevice, HouseholdDevices, PushTestResult, SessionState, SessionStatus, SignOutOthers,
    SignedInDevice, SignedInDeviceKind, SignedInDevices,
};
use wordperch_crypto::tokens::verifier;
use wordperch_library_api::inbox::{Inbox as _, Post};
use wordperch_notify_api::push::{Message, Push as _};
use wordperch_reading_api::inbox::Inbox;
use wordperch_reading_api::remote::Remote as _;
use wordperch_store::{Error, now};
use zeroize::Zeroizing;

use super::Api;
use super::access;
use super::account::{Call, Private, Stop, finish, no_content, ok, untrusted};
use super::account_changes::{self, Change};
use super::admin_access::{confirmed, password_guards};
use super::sign_in::READER_COOKIE;
use super::support::{cookie, error, header, query};
use crate::Services;

const DISPLAY_COOKIE: &str = "wordperch-display";
const KIND: &str = "x-wordperch-device-kind";
const NAME: &str = "x-wordperch-device-name";
const REMEMBERED: usize = 4096;
pub(super) const SECURITY: &str = "security";
const HELPER: &str = "helper";

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Rename(String),
    End(String),
    EndOthers,
    Test(String),
    Session,
    Household(String),
    EndHousehold { reader: String, device: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/devices") => return Some(Route::List),
        (&Method::POST, "me/devices/sign-out-others") => return Some(Route::EndOthers),
        (&Method::GET, "auth/session") => return Some(Route::Session),
        _ => {}
    }
    if let Some(rest) = local.strip_prefix("me/devices/") {
        return match (method, rest.strip_suffix("/test")) {
            (&Method::POST, Some(id)) => super::segment(id).map(Route::Test),
            (&Method::PUT, None) => super::segment(rest).map(Route::Rename),
            (&Method::DELETE, None) => super::segment(rest).map(Route::End),
            _ => None,
        };
    }
    let (reader, rest) = local.strip_prefix("admin/readers/")?.split_once('/')?;
    let reader = super::segment(reader)?;
    match (method, rest) {
        (&Method::GET, "devices") => Some(Route::Household(reader)),
        (&Method::DELETE, _) => {
            let device = super::segment(rest.strip_prefix("devices/")?)?;
            Some(Route::EndHousehold { reader, device })
        }
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Response {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => list(api, &call.parts).await,
        Route::Rename(id) => rename(api, &mut call, id).await,
        Route::End(id) => end(api, &call.parts, id).await,
        Route::EndOthers => end_others(api, &mut call).await,
        Route::Test(id) => test(api, &call.parts, id).await,
        Route::Session => session(api, &call.parts).await,
        Route::Household(reader) => household(api, reader).await,
        Route::EndHousehold { reader, device } => end_household(api, &call.parts, reader, device).await,
    };
    finish(Private::After, result)
}

pub(super) fn sent_origin<S: Services>(api: &Api<S>, parts: &Parts) -> Result<String, Stop> {
    header(&parts.headers, header::ORIGIN)
        .filter(|origin| api.trusted(Some(origin)))
        .ok_or_else(untrusted)
}

pub(super) fn session_token<S: Services>(parts: &Parts) -> Result<String, Stop> {
    if super::script_keys::carried(parts) {
        return Err(Stop::Reply(error(StatusCode::FORBIDDEN, "api_key_scope")));
    }
    cookie(&parts.headers, READER_COOKIE)
        .filter(|token| S::Accounts::token_shaped(token))
        .map(str::to_owned)
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))
}

pub(super) fn person<S: Services>(db: &Connection, token: &str, now: i64) -> wordperch_store::Result<Grant> {
    let grant = S::AccountsLocal::profile(db, Some(token), now)?;
    if grant.key || grant.display {
        return Err(Error::Failure("permission_denied"));
    }
    Ok(grant)
}

pub(super) const fn kind(kind: Kind) -> SignedInDeviceKind {
    match kind {
        Kind::Unknown => SignedInDeviceKind::Unknown,
        Kind::Phone => SignedInDeviceKind::Phone,
        Kind::Tablet => SignedInDeviceKind::Tablet,
        Kind::Browser => SignedInDeviceKind::Browser,
        Kind::Tv => SignedInDeviceKind::Tv,
    }
}

fn shown<S: Services>(
    db: &Connection,
    principal: &str,
    device: SignedIn,
    now: i64,
) -> wordperch_store::Result<SignedInDevice> {
    let reading = if device.kind == Kind::Tv && S::ReadingRemote::is_uuid(&device.id) {
        match S::ReadingRemote::now(db, principal, &device.id, now) {
            Ok(playing) => playing.title.filter(|_| playing.live),
            Err(Error::Failure(_)) => None,
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    Ok(SignedInDevice {
        id: device.id,
        name: device.name,
        kind: kind(device.kind),
        signed_in_at: device.signed_in_at,
        last_active_at: device.last_active_at,
        current: device.current,
        reading,
    })
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = session_token::<S>(parts)?;
    let found = api
        .db(move |store| {
            let devices = store.read(|db| {
                let now = now();
                let grant = person::<S>(db, &token, now)?;
                S::AccountsDevices::list(db, &grant.id, Some(&grant.digest), now)?
                    .into_iter()
                    .map(|device| shown::<S>(db, &grant.id, device, now))
                    .collect::<wordperch_store::Result<Vec<_>>>()
            })?;
            Ok(SignedInDevices {
                devices,
                password_to_sign_out_others: password_guards::<S>(store, &token)?,
            })
        })
        .await?;
    Ok(ok(&found))
}

async fn rename<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let input: DeviceName = call.json(1_000, "invalid_device_name").await?;
    let reader = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                S::AccountsDevices::rename(tx, &grant.id, &id, &input.name, now)?;
                Ok(grant.id)
            })
        })
        .await?;
    api.live.told(&reader);
    Ok(no_content())
}

async fn end<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let origin = sent_origin(api, parts)?;
    let token = session_token::<S>(parts)?;
    let device = id.clone();
    let (reader, ended, here) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                if S::AccountsDevices::id_of(tx, &grant.digest)?.as_deref() == Some(id.as_str()) {
                    S::AccountsReader::sign_out(tx, &token)?;
                    return Ok((grant.id, Some(grant.digest), true));
                }
                let ended = S::AccountsDevices::end(tx, &grant.id, &id, now)?;
                Ok((grant.id, ended, false))
            })
        })
        .await?;
    if let Some(session) = ended {
        api.study.forget_ended(&reader, &session);
    }
    api.live.ended(&reader, &device);
    Ok(if here {
        super::sessions::cleared(api, &origin)
    } else {
        no_content()
    })
}

async fn end_others<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let SignOutOthers { password } = call.json(4_000, "invalid_device_request").await?;
    let held = token.clone();
    if api.db(move |store| password_guards::<S>(store, &held)).await? {
        let password = password.ok_or(Stop::Fail(Error::Failure("account_password_needed")))?;
        confirmed(api, &token, Zeroizing::new(password)).await?;
    }
    let (reader, ended) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                let ended = S::AccountsDevices::end_others(tx, &grant.id, &grant.digest, now)?;
                Ok((grant.id, ended))
            })
        })
        .await?;
    for session in &ended {
        api.study.forget_ended(&reader, session);
    }
    api.live.all_ended(&reader);
    Ok(no_content())
}

async fn test<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let token = session_token::<S>(parts)?;
    let found = api
        .db(move |store| {
            store.read(|db| {
                let now = now();
                let grant = person::<S>(db, &token, now)?;
                let session = S::AccountsDevices::session_of(db, &grant.id, &id, now)?;
                match session {
                    Some(session) => Ok(S::NotifyPush::on_session(db, &session)?),
                    None if S::AccountsDevices::list(db, &grant.id, None, now)?
                        .iter()
                        .any(|device| device.id == id) =>
                    {
                        Ok(Vec::new())
                    }
                    None => Err(Error::Failure("device_not_found")),
                }
            })
        })
        .await?;
    if found.is_empty() {
        return Err(Stop::Fail(Error::Failure("device_notifications_off")));
    }
    let mut sent = false;
    for device in found {
        sent |= super::push::send_test(api, device).await?;
    }
    Ok(ok(&PushTestResult { sent }))
}

async fn session<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let state = match token {
        None => Session::SignedOut,
        Some(token) => {
            api.db(move |store| store.read(|db| S::AccountsDevices::session(db, &token, now())))
                .await?
        }
    };
    Ok(ok(&SessionState {
        state: match state {
            Session::SignedIn => SessionStatus::SignedIn,
            Session::SignedOut => SessionStatus::SignedOut,
            Session::SignedOutRemotely => SessionStatus::SignedOutRemotely,
        },
    }))
}

fn known<S: Services>(db: &Connection, reader: &str) -> wordperch_store::Result<()> {
    S::AccountsOwnerReaders::name(db, reader)?
        .map(drop)
        .ok_or(Error::Failure("provider_reader_not_found"))
}

async fn household<S: Services>(api: &Arc<Api<S>>, reader: String) -> Result<Response, Stop> {
    let devices = api
        .db(move |store| {
            store.read(|db| {
                known::<S>(db, &reader)?;
                S::AccountsDevices::list(db, &reader, None, now())
            })
        })
        .await?
        .into_iter()
        .map(|device| HouseholdDevice {
            id: device.id,
            name: device.name,
            kind: kind(device.kind),
            last_active_at: device.last_active_at,
        })
        .collect();
    Ok(ok(&HouseholdDevices { devices }))
}

async fn end_household<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: String,
    device: String,
) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let id = reader.clone();
    let admitted = access::of(parts)?.clone();
    let (ended, told) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                known::<S>(tx, &reader)?;
                let device_name = S::AccountsDevices::list(tx, &reader, None, now)?
                    .into_iter()
                    .find(|known| known.id == device)
                    .and_then(|known| known.name);
                let ended = S::AccountsDevices::end(tx, &reader, &device, now)?;
                let change = Change::SignedOut { device: device_name };
                Ok((ended, account_changes::tell::<S>(tx, &admitted, &reader, &change, now)?))
            })
        })
        .await?;
    told.deliver(api);
    if let Some(session) = ended {
        api.study.forget_ended(&id, &session);
    }
    Ok(no_content())
}

#[derive(Debug, Default)]
pub(super) struct Told {
    kind: Option<String>,
    name: Option<String>,
    user_agent: Option<String>,
    reader: Option<String>,
    display: Option<String>,
    left: Option<[u8; 32]>,
}

impl Told {
    pub(super) fn of(headers: &HeaderMap) -> Self {
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        Self {
            kind: text(KIND).map(str::to_owned),
            name: text(NAME).and_then(|raw| {
                percent_encoding::percent_decode_str(raw)
                    .decode_utf8()
                    .ok()
                    .map(std::borrow::Cow::into_owned)
            }),
            user_agent: text("user-agent").map(str::to_owned),
            reader: cookie(headers, READER_COOKIE).map(str::to_owned),
            display: cookie(headers, DISPLAY_COOKIE).map(str::to_owned),
            left: left::of(headers),
        }
    }

    fn described<S: Services>(&self) -> Described {
        S::AccountsDevices::describe(Agent {
            kind: self.kind.as_deref(),
            name: self.name.as_deref(),
            user_agent: self.user_agent.as_deref(),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Notices {
    named: bool,
    acts: bool,
    helpers: bool,
}

impl Notices {
    pub(super) fn of(parts: &Parts, display: bool) -> Self {
        Self {
            named: parts.headers.contains_key(KIND),
            acts: !display && !super::script_keys::carried(parts),
            helpers: query(&parts.uri, "helpers").as_deref() == Some("true"),
        }
    }

    pub(super) fn shown<S: Services>(
        self,
        db: &Connection,
        grant: &Grant,
        mut inbox: Inbox,
        now: i64,
    ) -> wordperch_store::Result<Inbox> {
        if !self.helpers {
            for item in inbox.items.iter_mut().filter(|item| item.kind == HELPER) {
                item.helper_id = None;
                "admin".clone_into(&mut item.kind);
            }
        }
        if !inbox.items.iter().any(|item| item.kind == SECURITY) {
            return Ok(inbox);
        }
        let current = self.acts.then_some(&grant.digest);
        let devices = S::AccountsDevices::list(db, &grant.id, current, now)?;
        inbox.items.retain(|item| {
            !devices
                .iter()
                .any(|device| device.current && Some(&device.id) == item.device_id.as_ref())
        });
        for item in inbox.items.iter_mut().filter(|item| item.kind == SECURITY) {
            item.device_id = item
                .device_id
                .take()
                .filter(|id| self.acts && devices.iter().any(|device| device.id == *id));
            if !self.named {
                "admin".clone_into(&mut item.kind);
            }
        }
        inbox.unread = inbox.items.iter().filter(|item| item.unread).count();
        Ok(inbox)
    }
}

#[derive(Debug, Default)]
pub(super) struct Seen(Mutex<HashMap<[u8; 32], i64>>);

impl Seen {
    fn due(&self, session: [u8; 32], now: i64) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.get(&session).is_some_and(|at| now - at < ACTIVE_SECONDS) {
            return false;
        }
        if seen.len() >= REMEMBERED {
            seen.retain(|_, at| now - *at < ACTIVE_SECONDS);
            if seen.len() >= REMEMBERED {
                seen.clear();
            }
        }
        seen.insert(session, now);
        true
    }
}

pub(super) async fn seen<S: Services>(api: &Arc<Api<S>>, told: &Told) {
    for (token, television) in [(&told.reader, false), (&told.display, true)] {
        let Some(token) = token.as_ref().filter(|t| S::Accounts::token_shaped(t)).cloned() else {
            continue;
        };
        let now = now();
        if !api.devices_seen.due(verifier(&token), now) {
            continue;
        }
        let described = told.described::<S>();
        let noted = api
            .db(move |store| {
                if store.read(|db| S::AccountsDevices::due(db, &token, television, now))? {
                    store.write(|tx| S::AccountsDevices::active(tx, &token, television, &described, now))?;
                }
                Ok(())
            })
            .await;
        if noted.is_err() {
            tracing::warn!("a device's last activity could not be saved");
        }
    }
}

pub(super) fn issued<S: Services>(reply: &Response) -> Option<String> {
    reply
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next()?.trim().split_once('='))
        .find(|(name, token)| *name == READER_COOKIE && S::Accounts::token_shaped(token))
        .map(|(_, token)| token.to_owned())
}

pub(super) fn device_words(described: &Described) -> String {
    described.name.clone().unwrap_or_else(|| {
        match described.kind {
            Kind::Phone => "A phone",
            Kind::Tablet => "A tablet",
            Kind::Browser => "A browser",
            Kind::Tv => "A TV",
            Kind::Unknown => "A device",
        }
        .to_owned()
    })
}

pub(super) struct Notice {
    pub(super) principal: String,
    pub(super) about: &'static str,
    pub(super) device: String,
    pub(super) title: &'static str,
    pub(super) body: String,
}

impl Notice {
    pub(super) fn post<S: Services>(&self, db: &Connection, now: i64) -> wordperch_store::Result<()> {
        S::LibraryInbox::post(
            db,
            &Post {
                principal: &self.principal,
                kind: SECURITY,
                title: self.title,
                body: &self.body,
                source: &format!("{}:{}", self.about, self.device),
                book: None,
                spoiler_chapter: None,
            },
            now,
        )
    }

    pub(super) fn message(&self, now: i64) -> Message {
        Message {
            id: format!("{}-{}", self.about, self.device),
            kind: "inbox".to_owned(),
            title: self.title.to_owned(),
            body: self.body.clone(),
            book: None,
            at: now,
        }
    }
}

fn new_sign_in(arrival: &Arrival) -> Notice {
    Notice {
        principal: arrival.principal.clone(),
        about: "sign-in",
        device: arrival.device.clone(),
        title: "New sign-in to your account",
        body: format!(
            "{} just signed in. If it wasn\u{2019}t you, sign it out.",
            device_words(&arrival.described)
        ),
    }
}

pub(super) async fn welcome<S: Services>(api: &Arc<Api<S>>, told: &Told, token: String) {
    let described = told.described::<S>();
    let (previous, session) = (left::replaced(told), verifier(&token));
    let arrived = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let arrival = S::AccountsDevices::arrived(tx, &token, &previous, &described, now)?;
                let Some(arrival) = arrival.filter(|arrival| arrival.others) else {
                    return Ok(None);
                };
                let notice = new_sign_in(&arrival);
                notice.post::<S>(tx, now)?;
                let elsewhere = S::NotifyPush::elsewhere(tx, &arrival.principal, &session)?;
                Ok(Some((notice.message(now), elsewhere)))
            })
        })
        .await;
    match arrived {
        Ok(Some((message, elsewhere))) => super::push::tell(api, elsewhere, message),
        Ok(None) => {}
        Err(_) => tracing::warn!("a new sign-in could not be announced"),
    }
}
