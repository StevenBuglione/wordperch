use std::cmp::Reverse;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::vault::Vault as _;
use wordperch_intelligence_api::consents::ConsentsCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::settings::SettingsCalls as _;
use wordperch_intelligence_api::usage::UsageCalls as _;

use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts_api::vault;
use wordperch_contract::types::ModelReceipt;
use wordperch_intelligence_api::gate::Usage as Reported;
use wordperch_intelligence_api::generation;
use wordperch_intelligence_api::usage::Privacy;
use wordperch_intelligence_api::usage::Receipt;
use wordperch_intelligence_api::usage::Resolution;
use wordperch_notebook_api::Notebook as _;

use wordperch_store::{Connection, Error, now};

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, act, early, id_in, no_content, ok, token, trusted, untrusted};
use crate::api::book::with_book;
use crate::api::catalog::reader;
use crate::api::speech::receipts as aloud;
use crate::{Ports, Services};

const RECONCILE: Duration = Duration::from_secs(15);

#[derive(Serialize)]
#[serde(untagged)]
enum Listed {
    Asked(Receipt),
    Aloud(ModelReceipt),
}

impl Listed {
    fn last(&self) -> i64 {
        match self {
            Self::Asked(receipt) => receipt.time,
            Self::Aloud(receipt) => receipt.aloud.as_ref().map_or(receipt.time, |aloud| aloud.until),
        }
    }
}

type Answer = (Private, Result<Response, Stop>);

fn expected(parts: &Parts) -> Option<Vec<u8>> {
    parts.headers.get("X-WordPerch-Reader").map(|v| v.as_bytes().to_vec())
}

fn same_reader(expected: Option<&[u8]>, reader: &str) -> wordperch_store::Result<()> {
    match expected {
        Some(e) if e != reader.as_bytes() => Err(Error::Failure("checkpoint_reader_changed")),
        _ => Ok(()),
    }
}

pub(super) async fn book_privacy<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Answer {
    (Private::Before, change_privacy(api, call, book).await)
}

pub(in crate::api) fn kept_private<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    change: &Privacy,
    now: i64,
) -> wordperch_store::Result<(Privacy, Vec<(String, i64)>)> {
    let set = S::AiUsage::set_privacy(db, reader, book, change)?;
    let forgotten = if set.private {
        S::Notebook::forget_tidied::<Ports<S>>(db, reader, book, now * 1_000)?
    } else {
        Vec::new()
    };
    Ok((set, forgotten))
}

async fn change_privacy<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, false).await)?;
    let change: Privacy = super::object(call, 1024, "invalid_preferences").await?;
    let who = reader(api, token.clone(), false).await?;
    same_reader(expected(&call.parts).as_deref(), &who.grant.id)?;
    with_book(api, &who, &book).await?;
    let id = who.grant.id.clone();
    let hidden = change.private.then(|| (id.clone(), book.clone()));
    let (privacy, forgotten) = act(api, token, false, true, move |db, g, now| {
        if g.id != id {
            return Err(Error::Failure("sign_in_required"));
        }
        kept_private::<S>(db, &g.id, &book, &change, now)
    })
    .await?;
    if let Some((reader, book)) = hidden {
        api.pages_changed(&reader, None, forgotten);
        api.forget_records_of_book(&reader, book).await;
    }
    Ok(ok(&privacy))
}

pub(super) async fn usage<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Answer {
    let answer = async {
        let token = early(token(api, parts, false).await)?;
        let expected = expected(parts);
        let list = act(api, token, false, false, move |db, g, now| {
            same_reader(expected.as_deref(), &g.id)?;
            let asked = S::AiUsage::usage(db, &g.id, now)?.into_iter().map(Listed::Asked);
            let aloud = aloud::listed::<S>(db, &g.id, now)?.into_iter().map(Listed::Aloud);
            let mut list: Vec<Listed> = asked.chain(aloud).collect();
            list.sort_by_key(|one| Reverse(one.last()));
            Ok(list)
        })
        .await?;
        Ok(ok(&list))
    };
    (Private::Before, answer.await)
}

pub(super) async fn receipt<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Answer {
    (Private::Before, check_receipt(api, parts, id).await)
}

async fn check_receipt<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    early(id_in(&id, 1..=64, "intelligence_receipt_not_found"))?;
    let expected = expected(parts);
    let (e, i) = (expected.clone(), id.clone());
    let (reader, target) = act(api, token.clone(), false, false, move |db, g, _| {
        same_reader(e.as_deref(), &g.id)?;
        Ok((g.id.clone(), S::AiUsage::reconcilable(db, &g.id, &i)?))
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
                S::AiLedger::report(db, &g.id, &i, Some(("failed", now)), &billed)?;
            }
            Ok(())
        })
        .await?;
    }
    let receipt = act(api, token, false, false, move |db, g, _| {
        same_reader(expected.as_deref(), &g.id)?;
        S::AiUsage::find(db, &g.id, &id)?.ok_or(Error::Failure("intelligence_receipt_not_found"))
    })
    .await?;
    Ok(ok(&receipt))
}

async fn route_model<S: Services>(api: &Arc<Api<S>>) -> Result<Option<String>, Stop> {
    if let Some(model) = &api.config.ai.providers.openrouter {
        return Ok(Some(model.clone()));
    }
    let owner = api.db(|store| store.read(S::AiSettings::reader_open_code)).await?;
    if !owner.on {
        return Ok(None);
    }
    let model = if wordperch_intelligence_api::settings::is_free_model(&owner.free_model) {
        owner.free_model
    } else {
        wordperch_intelligence_api::settings::DEFAULT_FREE_MODEL.to_owned()
    };
    Ok(wordperch_intelligence_api::settings::route_model_allowed(&model).then_some(model))
}

async fn lookup<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    provider: &str,
    reference: &str,
) -> Result<Option<Reported>, Stop> {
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

async fn ask_openrouter<S: Services>(
    api: &Arc<Api<S>>,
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
            let opened = store.read(|db| S::AccountsVault::opened(db, &aead, &principal, vault::OPENROUTER, now))?;
            if let Some((_, true)) = &opened {
                store.write(|tx| S::AccountsVault::mark_used(tx, &principal, vault::OPENROUTER, now))?;
            }
            Ok(opened.map(|(key, _)| key))
        })
        .await;
    let Ok(Some(key)) = opened else { return Ok(None) };
    let Some(client) = wordperch_net::client(Duration::from_secs(10), Duration::from_secs(30)) else {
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
            drop(
                api.db(move |store| {
                    store.write(|tx| S::AccountsVault::needs_relink(tx, &principal, vault::OPENROUTER, now()))
                })
                .await,
            );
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

pub(super) async fn resolve<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Answer {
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
            S::AiUsage::resolve(db, &g.id, &id, change.not_charged)
        })
        .await?;
        Ok(ok(&receipt))
    };
    (Private::Before, answer.await)
}

async fn consent_reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    let token = token(api, parts, false).await?;
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, now()))
        .await?;
    Ok(grant.id)
}

pub(super) async fn consent<S: Services>(api: &Arc<Api<S>>, call: &mut Call, provider: String) -> Answer {
    let answer = async {
        let method = call.parts.method.clone();
        if method != Method::GET && !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let reader = consent_reader(api, &call.parts).await?;
        match method {
            Method::GET => {
                let language = crate::api::support::language(&call.parts);
                let terms = api
                    .db(move |store| store.write(|tx| S::AiConsents::terms(tx, &reader, &provider, language)))
                    .await?;
                Ok(ok(&terms))
            }
            Method::PUT => {
                let change: wordperch_intelligence_api::consents::Change =
                    super::object(call, 1024, "intelligence_spend_invalid").await?;
                let consent = api
                    .db(move |store| store.write(|tx| S::AiConsents::accept(tx, &reader, &provider, &change, now())))
                    .await?;
                Ok(ok(&consent))
            }
            _ => {
                api.db(move |store| store.write(|tx| S::AiConsents::withdraw(tx, &reader, &provider)))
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
