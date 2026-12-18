//! A book kept away from remote models, the reader's receipts and their "Check again", and spending consents (Kotlin
//! `AssistantRoutes.kt` with `Library.bookPrivacy`, `modelUsage`, `checkReceipt`, `resolveReceipt`, and
//! `AiConsentRoutes.kt`).

use std::sync::Arc;
use std::time::Duration;

use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_accounts::{Error, now, reader as accounts, vault};
use wordperch_intelligence::gate::{self, Usage as Reported};
use wordperch_intelligence::usage::{self, Privacy, Resolution};
use wordperch_intelligence::{consents, generation, settings};

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, act, early, id_in, no_content, ok, token, trusted, untrusted};
use crate::api::book::with_book;
use crate::api::catalog::reader;
use crate::api::edition::permitted;
use crate::api::support::{cookie, error};

const READER_COOKIE: &str = "wordperch-reader";
const DISPLAY_COOKIE: &str = "wordperch-display";
/// One read of a provider's record (`ReaderProviders.RECONCILE_MILLIS`).
const RECONCILE: Duration = Duration::from_secs(15);

type Answer = (Private, Result<Response, Stop>);

/// The reader the device expects (`X-WordPerch-Reader`), checked against who is signed in.
fn expected(parts: &Parts) -> Option<Vec<u8>> {
    parts.headers.get("X-WordPerch-Reader").map(|v| v.as_bytes().to_vec())
}

fn same_reader(expected: Option<&[u8]>, reader: &str) -> wordperch_accounts::Result<()> {
    match expected {
        Some(e) if e != reader.as_bytes() => Err(Error::Failure("checkpoint_reader_changed")),
        _ => Ok(()),
    }
}

/// `PUT /me/books/{id}/intelligence`.
pub(super) async fn book_privacy(api: &Arc<Api>, call: &mut Call, book: String) -> Answer {
    (Private::Before, change_privacy(api, call, book).await)
}

async fn change_privacy(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, false).await)?;
    let change: Privacy = super::object(call, 1024, "invalid_preferences").await?;
    let who = reader(api, token.clone(), false).await?;
    same_reader(expected(&call.parts).as_deref(), &who.grant.id)?;
    with_book(api, &who, &book).await?;
    let id = who.grant.id.clone();
    let privacy = act(api, token, false, true, move |db, g, _| {
        if g.id != id {
            return Err(Error::Failure("sign_in_required"));
        }
        usage::set_privacy(db, &g.id, &book, &change)
    })
    .await?;
    Ok(ok(&privacy))
}

/// `GET /me/intelligence/usage`.
pub(super) async fn usage(api: &Arc<Api>, parts: &Parts) -> Answer {
    let answer = async {
        let token = early(token(api, parts, false).await)?;
        let expected = expected(parts);
        let list = act(api, token, false, false, move |db, g, now| {
            same_reader(expected.as_deref(), &g.id)?;
            usage::usage(db, &g.id, now)
        })
        .await?;
        Ok(ok(&list))
    };
    (Private::Before, answer.await)
}

/// `GET /me/intelligence/usage/{id}`: an unknown request the provider named is looked up in its own record first.
pub(super) async fn receipt(api: &Arc<Api>, parts: &Parts, id: String) -> Answer {
    (Private::Before, check_receipt(api, parts, id).await)
}

async fn check_receipt(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    early(id_in(&id, 1..=64, "intelligence_receipt_not_found"))?;
    let expected = expected(parts);
    let (e, i) = (expected.clone(), id.clone());
    let (reader, target) = act(api, token.clone(), false, false, move |db, g, _| {
        same_reader(e.as_deref(), &g.id)?;
        Ok((g.id.clone(), usage::reconcilable(db, &g.id, &i)?))
    })
    .await?;
    let billed = match target {
        Some((provider, reference)) => lookup(api, &reader, &provider, &reference).await?,
        None => None,
    };
    if let Some(billed) = billed {
        let i = id.clone();
        act(api, token.clone(), false, true, move |db, g, now| {
            if g.id == reader {
                gate::report(db, &g.id, &i, Some(("failed", now)), &billed)?;
            }
            Ok(())
        })
        .await?;
    }
    let receipt = act(api, token, false, false, move |db, g, _| {
        same_reader(expected.as_deref(), &g.id)?;
        usage::find(db, &g.id, &id)?.ok_or(Error::Failure("intelligence_receipt_not_found"))
    })
    .await?;
    Ok(ok(&receipt))
}

/// The model of the readers' OpenRouter route Kotlin holds now (S19), read from the settings as Kotlin built it: the
/// environment's, else the owner's free model while readers' OpenCode is on. `None` when there is no such route,
/// including one Kotlin can't build: it doesn't start with one, and the change that names one fails before its
/// accounts change (see `admin::put`).
async fn route_model(api: &Arc<Api>) -> Result<Option<String>, Stop> {
    if let Some(model) = &api.config.ai.providers.openrouter {
        return Ok(Some(model.clone()));
    }
    let owner = api.db(|store| store.read(settings::reader_open_code)).await?;
    if !owner.on {
        return Ok(None);
    }
    let model = if settings::is_free_model(&owner.free_model) {
        owner.free_model
    } else {
        settings::DEFAULT_FREE_MODEL.to_owned()
    };
    Ok(settings::route_model_allowed(&model).then_some(model))
}

/// `ReaderProviders.usage`: OpenRouter's record of a request it ran for `reader`, read with their own key and without
/// sending anything; `None` when it has none, keeps none or can't be asked now (or OpenRouter's address is one Kotlin
/// refuses, so it has no route). Only OpenRouter keeps such records. A cost Kotlin can't hold in a `Long` fails with
/// its `ArithmeticException`.
async fn lookup(api: &Arc<Api>, reader: &str, provider: &str, reference: &str) -> Result<Option<Reported>, Stop> {
    if provider != "openrouter" {
        return Ok(None);
    }
    let Some(model) = route_model(api).await? else {
        return Ok(None);
    };
    let Some(base) = api.config.ai.openrouter_api.clone() else {
        return Ok(None);
    };
    match tokio::time::timeout(RECONCILE, ask_openrouter(api, &base, reader, reference, &model)).await {
        Ok(Err(generation::Overflow)) => Err(Stop::Fail(Error::Unhandled(generation::OVERFLOW.to_owned()))),
        Ok(Ok(found)) => Ok(found),
        Err(_) => Ok(None),
    }
}

/// `OpenRouterProvider.usage`: the reader's key from their vault (marked used), then `generation?id=`. A key
/// OpenRouter refuses is marked for linking again.
async fn ask_openrouter(
    api: &Arc<Api>,
    base: &str,
    reader: &str,
    reference: &str,
    model: &str,
) -> Result<Option<Reported>, generation::Overflow> {
    if !generation::reference_shaped(reference) {
        return Ok(None);
    }
    let Some(aead) = api.aead() else { return Ok(None) };
    let principal = reader.to_owned();
    let opened = api
        .db(move |store| {
            let now = now();
            let opened = store.read(|db| vault::opened(db, &aead, &principal, vault::OPENROUTER, now))?;
            if let Some((_, true)) = &opened {
                store.write(|tx| vault::mark_used(tx, &principal, vault::OPENROUTER, now))?;
            }
            Ok(opened.map(|(key, _)| key))
        })
        .await;
    let Ok(Some(key)) = opened else { return Ok(None) };
    let Some(client) = wordperch_notify::guard::client(Duration::from_secs(10), Duration::from_secs(30)) else {
        return Ok(None);
    };
    let sent = client
        .get(format!("{base}/generation?id={reference}"))
        .header("Authorization", format!("Bearer {}", key.as_str()))
        .header("Accept", "application/json")
        .send()
        .await;
    drop(key);
    let Ok(mut reply) = sent else { return Ok(None) };
    match reply.status().as_u16() {
        401 => {
            let principal = reader.to_owned();
            let _ = api
                .db(move |store| store.write(|tx| vault::needs_relink(tx, &principal, vault::OPENROUTER, now())))
                .await;
            Ok(None)
        }
        200 => {
            let mut body = Vec::new();
            loop {
                match reply.chunk().await {
                    Ok(Some(chunk)) => body.extend_from_slice(&chunk),
                    Ok(None) => break,
                    Err(_) => return Ok(None),
                }
                if body.len() > generation::MAX_REPLY {
                    return Ok(None);
                }
            }
            generation::record(&body, reference, model)
        }
        _ => Ok(None),
    }
}

/// `PUT /me/intelligence/usage/{id}`: the reader says whether an unknown request was charged.
pub(super) async fn resolve(api: &Arc<Api>, call: &mut Call, id: String) -> Answer {
    let answer = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let token = early(token(api, &call.parts, false).await)?;
        early(id_in(&id, 1..=64, "intelligence_receipt_not_found"))?;
        let change: Resolution = super::object(call, 256, "invalid_preferences").await?;
        let expected = expected(&call.parts);
        let receipt = act(api, token, false, true, move |db, g, _| {
            same_reader(expected.as_deref(), &g.id)?;
            usage::resolve(db, &g.id, &id, change.not_charged)
        })
        .await?;
        Ok(ok(&receipt))
    };
    (Private::Before, answer.await)
}

/// `AiConsentRoutes.reader()`: a reader's session only. A TV is told to consent on another device.
async fn consent_reader(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_none() {
        let tv = cookie(&parts.headers, DISPLAY_COOKIE).is_some();
        let (status, code) = if tv {
            (StatusCode::FORBIDDEN, "ai_sign_in_on_tv")
        } else {
            (StatusCode::UNAUTHORIZED, "sign_in_required")
        };
        return Err(Stop::Reply(error(status, code)));
    }
    let token = token(api, parts, false).await?;
    let grant = api
        .db(move |store| accounts::signed_in(store, token.as_deref(), false, now()))
        .await?;
    Ok(grant.id)
}

/// `GET`, `PUT` and `DELETE /me/ai/{provider}/consent`. Every refusal comes before the reply is private.
pub(super) async fn consent(api: &Arc<Api>, call: &mut Call, provider: String) -> Answer {
    let answer = async {
        let method = call.parts.method.clone();
        if method != Method::GET && !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let reader = consent_reader(api, &call.parts).await?;
        match method {
            Method::GET => {
                let terms = api
                    .db(move |store| store.write(|tx| consents::terms(tx, &reader, &provider)))
                    .await?;
                Ok(ok(&terms))
            }
            Method::PUT => {
                let change: consents::Change = super::object(call, 1024, "intelligence_spend_invalid").await?;
                let consent = api
                    .db(move |store| store.write(|tx| consents::accept(tx, &reader, &provider, &change, now())))
                    .await?;
                Ok(ok(&consent))
            }
            _ => {
                api.db(move |store| store.write(|tx| consents::withdraw(tx, &reader, &provider)))
                    .await?;
                Ok(no_content())
            }
        }
    };
    (Private::After, answer.await)
}

#[cfg(test)]
mod tests {
    use super::same_reader;

    #[test]
    fn a_device_expecting_another_reader_is_refused() {
        assert!(same_reader(None, "a").is_ok());
        assert!(same_reader(Some(b"a"), "a").is_ok());
        assert!(same_reader(Some(b"b"), "a").is_err());
    }
}
