use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_core::language::Language;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::inbox::told::Told;
use wordperch_notify_api::push::Push as _;
use wordperch_notify_api::sender::Sender as _;
use wordperch_notify_api::vapid::Vapid as _;
use wordperch_reading_api::account::Account as _;
use wordperch_reading_api::inbox::InboxCalls as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::Value;
use wordperch_crypto::webpush::VapidKey;
use wordperch_net::Policy;
use wordperch_notify_api::push as devices;
use wordperch_notify_api::push::{Config, Device, DeviceInput, Message, Notice, TestResult};
use wordperch_notify_api::sender::Outcome;
use wordperch_reading_api::inbox::Inbox;
use wordperch_store::{Error, now};

use super::account::{Call, Private, Stop, act, finish, no_content, ok, token, trusted, untrusted};
use super::catalog::{borrowed_books, combined, scheduled};
use super::{Api, diagnostics};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Config,
    Save(String),
    Remove(String),
    Test(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let rest = local.strip_prefix("me/push/")?;
    if let Some(device) = rest.strip_suffix("/test") {
        return (method == Method::POST).then(|| super::segment(device).map(Route::Test))?;
    }
    match (method, rest) {
        (&Method::GET, "config") => Some(Route::Config),
        (&Method::PUT, device) => super::segment(device).map(Route::Save),
        (&Method::DELETE, device) => super::segment(device).map(Route::Remove),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Config => (Private::Before, config(api, &call.parts).await),
        Route::Save(device) => (Private::After, save(api, &mut call, device).await),
        Route::Remove(device) => (Private::After, remove(api, &call.parts, device).await),
        Route::Test(device) => (Private::Before, test(api, &call.parts, device).await),
    };
    Ok(finish(private, result))
}

async fn vapid_key<S: Services>(api: &Arc<Api<S>>) -> Result<VapidKey, Stop> {
    let aead = api.aead().ok_or_else(super::served::unavailable)?;
    Ok(api
        .db(move |store| store.write(|tx| S::NotifyVapid::get_or_create(tx, &aead)))
        .await?)
}

async fn config<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    api.db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, now()))
        .await?;
    let key = vapid_key(api).await?;
    Ok(ok(&Config {
        web_push_key: wordperch_crypto::webpush::b64(key.public()),
        relay: api.config.push.relay.is_some(),
    }))
}

async fn save<S: Services>(api: &Arc<Api<S>>, call: &mut Call, device: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let mut input: DeviceInput = call.json(4_000, "invalid_push_device").await?;
    input.language = super::support::asked_language(&call.parts);
    let token = token(api, &call.parts, false).await?;
    let options = &api.config.push;
    if input.transport != "relay" {
        let endpoint = S::NotifyPush::endpoint_form(&input.endpoint, options.allow_private)?;
        let port = endpoint
            .port
            .unwrap_or(if endpoint.scheme == "https" { 443 } else { 80 });
        let policy = Policy::Push {
            allow_private: options.allow_private,
        };
        if wordperch_net::check(&endpoint.host, port, policy).await.is_none() {
            return Err(Stop::Fail(Error::Failure("invalid_push_endpoint")));
        }
    }
    let rules = devices::Rules {
        relay_on: options.relay.is_some(),
        allow_private: options.allow_private,
    };
    act(api, token, false, true, move |db, grant, now| {
        let owner = wordperch_notify_api::push::Owner {
            principal: &grant.id,
            session: &grant.session()?,
        };
        S::NotifyPush::save(db, owner, &device, &input, rules, now)
    })
    .await?;
    Ok(no_content())
}

async fn remove<S: Services>(api: &Arc<Api<S>>, parts: &Parts, device: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    if !S::NotifyPush::valid_device(&device) {
        return Err(Stop::Fail(Error::Failure("invalid_push_device")));
    }
    act(api, token, false, true, move |db, grant, _| {
        Ok(S::NotifyPush::remove(db, &grant.id, &device)?)
    })
    .await?;
    Ok(no_content())
}

async fn test<S: Services>(api: &Arc<Api<S>>, parts: &Parts, device: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let found = act(api, token, false, false, move |db, grant, _| {
        Ok(S::NotifyPush::device(db, &grant.id, &device)?)
    })
    .await?
    .ok_or(Stop::Fail(Error::Failure("push_device_not_found")))?;
    let sent = send_test(api, found).await?;
    Ok(ok(&TestResult { sent }))
}

pub(super) async fn send_test<S: Services>(api: &Arc<Api<S>>, found: Device) -> Result<bool, Stop> {
    let now = now();
    let key = vapid_key(api).await?;
    let message = S::NotifyPush::test_message(&found, now);
    let (outcome, error) = S::NotifySender::send(&api.config.push, &found, &message, &key, now).await;
    if outcome != Outcome::Sent {
        tracing::warn!(transport = %found.transport, error = error.as_deref().unwrap_or(""), "push test failed");
    }
    record(api, found, outcome, error, 0, now).await?;
    Ok(outcome == Outcome::Sent)
}

pub(super) fn tell<S: Services>(api: &Arc<Api<S>>, devices: Vec<Device>, notice: Notice) {
    if devices.is_empty() {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let mut key = None;
        for device in devices {
            let message = notice.message(device.language);
            let sent = deliver(&api, &mut key, &device, &[message], notice.at).await;
            let recorded = match sent {
                Ok((outcome, error)) => record(&api, device, outcome, error, 0, notice.at).await,
                Err(stop) => Err(stop),
            };
            if recorded.is_err() {
                tracing::warn!("a security notice could not be pushed");
            }
        }
    });
}

pub(super) async fn tell_reader<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    kind: &str,
    told: Told,
) -> Result<(), Stop> {
    let principal = reader.to_owned();
    let found = api
        .db(move |store| store.read(|db| Ok(S::NotifyPush::for_principal(db, &principal)?)))
        .await?;
    let start = now();
    let notice = Notice {
        id: format!("{kind}-{start}"),
        kind: kind.to_owned(),
        told,
        at: start,
    };
    let mut key: Option<VapidKey> = None;
    for device in found {
        let message = notice.message(device.language);
        let (outcome, error) = deliver(api, &mut key, &device, &[message], start).await?;
        record(api, device, outcome, error, 0, start).await?;
    }
    Ok(())
}

async fn record<S: Services>(
    api: &Arc<Api<S>>,
    device: Device,
    outcome: Outcome,
    error: Option<String>,
    through: i64,
    now: i64,
) -> Result<(), Stop> {
    api.db(move |store| {
        store.write(|tx| {
            match outcome {
                Outcome::Sent => S::NotifyPush::delivered(tx, &device, through, now)?,
                Outcome::Gone => S::NotifyPush::remove(tx, &device.principal, &device.id)?,
                Outcome::Retry => S::NotifyPush::failed(tx, &device, error.as_deref().unwrap_or("failed"))?,
            }
            Ok(())
        })
    })
    .await?;
    Ok(())
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            if !api.serves_books().await {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            if diagnostics::round("push", round(&api)).await.is_err() {
                tracing::warn!("push delivery round failed");
            }
            tokio::time::sleep(api.config.push_round).await;
        }
    });
}

enum Reach {
    Gone,
    Skip,
    Inbox(Vec<(Language, Inbox)>),
}

async fn round<S: Services>(api: &Arc<Api<S>>) -> Result<(), Stop> {
    let start = now();
    let principals = api
        .db(move |store| store.write(|tx| Ok(S::NotifyPush::principals(tx, start)?)))
        .await?;
    let mut key: Option<VapidKey> = None;
    for principal in principals {
        let inboxes = match reach(api, &principal).await? {
            Reach::Gone => {
                let p = principal.clone();
                api.db(move |store| store.write(|tx| Ok(S::NotifyPush::remove_all(tx, &p)?)))
                    .await?;
                continue;
            }
            Reach::Skip => continue,
            Reach::Inbox(inboxes) => inboxes,
        };
        let p = principal.clone();
        let (found, prefs, last_read) = api
            .db(move |store| {
                store.read(|db| {
                    let prefs = S::ReadingAccount::preferences(db, &p)?.values;
                    Ok((
                        S::NotifyPush::for_principal(db, &p)?,
                        prefs,
                        S::NotifyPush::last_read_at(db, &p)?,
                    ))
                })
            })
            .await?;
        let lookup = |name: &str| prefs.get(name).and_then(Value::as_str).map(str::to_owned);
        for device in found {
            let Some((_, inbox)) = inboxes.iter().find(|(language, _)| *language == device.language) else {
                continue;
            };
            let Some((messages, through)) = S::NotifyPush::due(&device, &inbox.items, &lookup, last_read, start) else {
                continue;
            };
            let (outcome, error) = deliver(api, &mut key, &device, &messages, start).await?;
            record(api, device, outcome, error, through, start).await?;
        }
    }
    Ok(())
}

async fn deliver<S: Services>(
    api: &Arc<Api<S>>,
    key: &mut Option<VapidKey>,
    device: &Device,
    messages: &[Message],
    now: i64,
) -> Result<(Outcome, Option<String>), Stop> {
    for message in messages {
        let vapid = match key {
            Some(vapid) => vapid,
            None => key.insert(vapid_key(api).await?),
        };
        let (outcome, why) = S::NotifySender::send(&api.config.push, device, message, vapid, now).await;
        if outcome != Outcome::Sent {
            tracing::warn!(transport = %device.transport, error = why.as_deref().unwrap_or(""), "push failed");
            return Ok((outcome, why));
        }
    }
    Ok((Outcome::Sent, None))
}

async fn reach<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reach, Stop> {
    let reader = match scheduled(api, principal).await {
        Ok(reader) => reader,
        Err(Stop::Fail(Error::Failure(_))) => return unopened(api, principal).await,
        Err(other) => return Err(other),
    };
    let upstream = match combined(api, &reader).await {
        Ok(upstream) => upstream,
        Err(Stop::Fail(Error::Failure("sign_in_required" | "no_library"))) => return unopened(api, principal).await,
        Err(Stop::Fail(Error::Failure(_)) | Stop::Library(_) | Stop::Reply(_)) => return Ok(Reach::Skip),
        Err(other) => return Err(other),
    };
    if upstream.missed.iter().any(|(away, _)| *away == reader.connection) {
        return Ok(Reach::Skip);
    }
    let view = upstream.view();
    let inbox = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !S::AccountsUpstream::still_current(tx, &reader.linked, &reader.connection)? {
                    return Ok(None);
                }
                let id = &reader.grant.id;
                let borrowed = borrowed_books::<S>(tx, id, &view, now)?;
                let mut visible = |ids: &[String]| {
                    let mut seen: HashSet<String> = S::LibraryCatalogQuery::view_visible_books(&view, tx, ids)?
                        .into_iter()
                        .collect();
                    seen.extend(ids.iter().filter(|id| borrowed.contains(*id)).cloned());
                    Ok(seen)
                };
                spoken(&S::NotifyPush::for_principal(tx, id)?)
                    .into_iter()
                    .map(|language| {
                        Ok((
                            language,
                            S::ReadingInbox::inbox(tx, id, None, language, now, &mut visible)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, Error>>()
                    .map(Some)
            })
        })
        .await?;
    match inbox {
        Some(inboxes) => Ok(Reach::Inbox(inboxes)),
        None => unopened(api, principal).await,
    }
}

fn spoken(devices: &[Device]) -> BTreeSet<Language> {
    if devices.is_empty() {
        return BTreeSet::from([Language::default()]);
    }
    devices.iter().map(|device| device.language).collect()
}

async fn unopened<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<Reach, Stop> {
    let principal = principal.to_owned();
    let remains = api
        .db(move |store| store.read(|db| S::AccountsReader::still_a_reader(db, &principal)))
        .await?;
    Ok(if remains { Reach::Skip } else { Reach::Gone })
}

#[cfg(test)]
mod tests;
