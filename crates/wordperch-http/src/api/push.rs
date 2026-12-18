//! Alerts while WordPerch is closed (Kotlin `AccountRoutes.kt` push routes, `Library.push*`): each device registers
//! itself with its own keys, and once a minute the push round tells every device what is new in its reader's Inbox.
//! The round runs here, and Kotlin's is off (`WORDPERCH_KOTLIN_OFF=push`) whenever these routes are served, so no
//! message is ever sent twice. Readers only: a TV has no push.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde_json::Value;
use wordperch_accounts::reader::{self, Grant};
use wordperch_accounts::{Error, now, upstream};
use wordperch_crypto::webpush::VapidKey;
use wordperch_library::loans;
use wordperch_notify::guard::{self, Policy};
use wordperch_notify::push::{self as devices, Config, Device, DeviceInput, Message, TestResult};
use wordperch_notify::sender::{self, Outcome};
use wordperch_notify::vapid;
use wordperch_reading::inbox::Inbox;

use super::Api;
use super::account::{Call, Private, Stop, act, finish, no_content, ok, token, trusted, untrusted};
use super::catalog::{Reader, scheduled, with_upstream};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Config,
    Save(String),
    Remove(String),
    Test(String),
}

/// `local` is the path after `/api/v2/`.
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

pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Config => (Private::Before, config(api, &call.parts).await),
        Route::Save(device) => (Private::After, save(api, &mut call, device).await),
        Route::Remove(device) => (Private::After, remove(api, &call.parts, device).await),
        Route::Test(device) => (Private::Before, test(api, &call.parts, device).await),
    };
    finish(call, private, result)
}

/// The server's VAPID key, made in one transaction the first time it's needed.
async fn vapid_key(api: &Arc<Api>) -> Result<VapidKey, Stop> {
    let aead = api.aead().ok_or_else(super::served::unavailable)?;
    Ok(api
        .db(move |store| store.write(|tx| vapid::get_or_create(tx, &aead)))
        .await?)
}

async fn config(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    api.db(move |store| reader::signed_in(store, token.as_deref(), false, now()))
        .await?;
    let key = vapid_key(api).await?;
    Ok(ok(&Config {
        web_push_key: wordperch_crypto::webpush::b64(key.public()),
        relay: api.config.push.relay.is_some(),
    }))
}

/// Kotlin's `pushSave`: the endpoint's name is looked up before the transaction, which only stores.
async fn save(api: &Arc<Api>, call: &mut Call, device: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: DeviceInput = call.json(4_000, "invalid_push_device").await?;
    let token = token(api, &call.parts, false).await?;
    let options = &api.config.push;
    if input.transport != "relay" {
        let endpoint = devices::endpoint_form(&input.endpoint, options.allow_private)?;
        let port = endpoint
            .port
            .unwrap_or(if endpoint.scheme == "https" { 443 } else { 80 });
        let policy = Policy::Push {
            allow_private: options.allow_private,
        };
        if guard::check(&endpoint.host, port, policy).await.is_none() {
            return Err(Stop::Fail(Error::Failure("invalid_push_endpoint")));
        }
    }
    let rules = devices::Rules {
        relay_on: options.relay.is_some(),
        allow_private: options.allow_private,
    };
    act(api, token, false, true, move |db, grant, now| {
        devices::save(db, &grant.id, &grant.session()?, &device, &input, rules, now)
    })
    .await?;
    Ok(no_content())
}

async fn remove(api: &Arc<Api>, parts: &Parts, device: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    if !devices::valid_device(&device) {
        return Err(Stop::Fail(Error::Failure("invalid_push_device")));
    }
    act(api, token, false, true, move |db, grant, _| {
        Ok(devices::remove(db, &grant.id, &device)?)
    })
    .await?;
    Ok(no_content())
}

/// Sends one alert to the device now, so the reader can see alerts work.
async fn test(api: &Arc<Api>, parts: &Parts, device: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let found = act(api, token, false, false, move |db, grant, _| {
        Ok(devices::device(db, &grant.id, &device)?)
    })
    .await?
    .ok_or(Stop::Fail(Error::Failure("push_device_not_found")))?;
    let now = now();
    let key = vapid_key(api).await?;
    let message = devices::test_message(&found, now);
    let (outcome, error) = sender::send(&api.config.push, &found, &message, &key, now).await;
    if outcome != Outcome::Sent {
        tracing::warn!(transport = %found.transport, error = error.as_deref().unwrap_or(""), "push test failed");
    }
    record(api, found, outcome, error, 0, now).await?;
    Ok(ok(&TestResult {
        sent: outcome == Outcome::Sent,
    }))
}

/// Keeps what one send to `device` came to: delivered up to `through`, the device gone, or one more failure.
async fn record(
    api: &Arc<Api>,
    device: Device,
    outcome: Outcome,
    error: Option<String>,
    through: i64,
    now: i64,
) -> Result<(), Stop> {
    api.db(move |store| {
        store.write(|tx| {
            match outcome {
                Outcome::Sent => devices::delivered(tx, &device, through, now)?,
                Outcome::Gone => devices::remove(tx, &device.principal, &device.id)?,
                Outcome::Retry => devices::failed(tx, &device, error.as_deref().unwrap_or("failed"))?,
            }
            Ok(())
        })
    })
    .await?;
    Ok(())
}

/// Starts the push round: at start, then every minute (`WORDPERCH_PUSH_ROUND_SECONDS`, for tests), while a library
/// is served. A failed round is tried again on the next.
pub(super) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        loop {
            if !*api.upstream.ready_signal().borrow() || !api.serves_library().await {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            if round(&api).await.is_err() {
                tracing::warn!("push delivery round failed");
            }
            tokio::time::sleep(api.config.push_round).await;
        }
    });
}

/// What a reader's devices are told about.
enum Reach {
    /// The reader may no longer be reached: their devices go.
    Gone,
    /// Their library couldn't be asked now: nothing is sent this round.
    Skip,
    Inbox(Inbox),
}

/// `pushRound`: for every reader with a device that asked, their Inbox as they may see it now, and to each device
/// what is new to it. A reader who lost access loses their devices; an outage sends nothing.
async fn round(api: &Arc<Api>) -> Result<(), Stop> {
    let start = now();
    let principals = api
        .db(move |store| store.write(|tx| Ok(devices::principals(tx, start)?)))
        .await?;
    let mut key: Option<VapidKey> = None;
    for principal in principals {
        let inbox = match reach(api, &principal).await? {
            Reach::Gone => {
                let p = principal.clone();
                api.db(move |store| store.write(|tx| Ok(devices::remove_all(tx, &p)?)))
                    .await?;
                continue;
            }
            Reach::Skip => continue,
            Reach::Inbox(inbox) => inbox,
        };
        let p = principal.clone();
        let (found, prefs, last_read) = api
            .db(move |store| {
                store.read(|db| {
                    let prefs = wordperch_reading::account::preferences(db, &p)?.values;
                    Ok((devices::for_principal(db, &p)?, prefs, devices::last_read_at(db, &p)?))
                })
            })
            .await?;
        let lookup = |name: &str| prefs.get(name).and_then(Value::as_str).map(str::to_owned);
        for device in found {
            let Some((messages, through)) = devices::due(&device, &inbox.items, &lookup, last_read, start) else {
                continue;
            };
            let (outcome, error) = deliver(api, &mut key, &device, &messages, start).await?;
            record(api, device, outcome, error, through, start).await?;
        }
    }
    Ok(())
}

/// Sends `messages` in order, stopping at the first that isn't delivered.
async fn deliver(
    api: &Arc<Api>,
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
        let (outcome, why) = sender::send(&api.config.push, device, message, vapid, now).await;
        if outcome != Outcome::Sent {
            tracing::warn!(transport = %device.transport, error = why.as_deref().unwrap_or(""), "push failed");
            return Ok((outcome, why));
        }
    }
    Ok((Outcome::Sent, None))
}

/// Kotlin's `grantForSchedule` then `inboxFor`: the reader's Inbox, naming only books they may see now.
async fn reach(api: &Arc<Api>, principal: &str) -> Result<Reach, Stop> {
    let reader = match scheduled(api, principal).await {
        Ok(reader) => reader,
        Err(Stop::Fail(Error::Failure(_))) => return Ok(Reach::Gone),
        Err(other) => return Err(other),
    };
    let upstream = match with_upstream(api, &reader).await {
        Ok(upstream) => upstream,
        Err(Stop::Fail(Error::Failure("sign_in_required"))) => return Ok(Reach::Gone),
        Err(Stop::Fail(Error::Failure(_)) | Stop::Library(_) | Stop::Forward) => return Ok(Reach::Skip),
        Err(other) => return Err(other),
    };
    let view = upstream.view(&reader.connection);
    let Reader {
        linked,
        connection,
        grant,
        ..
    } = reader;
    let inbox = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !upstream::still_current(tx, &linked, &connection)? {
                    return Ok(None);
                }
                let Grant { id, .. } = grant;
                let borrowed: HashSet<String> = loans::borrowed(tx, &id, now)?.into_iter().map(|l| l.book).collect();
                wordperch_reading::inbox::inbox(tx, &id, now, &mut |ids: &[String]| {
                    let mut seen: HashSet<String> = view.visible_books(tx, ids)?.into_iter().collect();
                    seen.extend(ids.iter().filter(|id| borrowed.contains(*id)).cloned());
                    Ok(seen)
                })
                .map(Some)
            })
        })
        .await?;
    Ok(inbox.map_or(Reach::Gone, Reach::Inbox))
}
