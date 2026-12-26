use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::display::{Display as _, Lending, Lent};
use wordperch_contract::types::DisplayAi;
use wordperch_intelligence_api::tasks::problems::{TV_BY_USE_OFF, TV_OFF};
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_permissions_api::{Permission, Through};
use wordperch_providers_api::gate::TaskProvider;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::routes::AccountRoute as _;
use wordperch_providers_api::{AccountStatus, PAID_BY_USE};
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::access::person_may;
use super::super::account::{Call, Stop, no_content};
use super::super::catalog::Reader;
use super::super::running;
use super::super::signed_in::{person, sent_origin, session_token};
use crate::Services;

const KEY: &str = "api_key";
const REMEMBERED: usize = 32;

#[derive(Debug, Default)]
pub(super) struct Asked(Mutex<HashMap<String, VecDeque<String>>>);

impl Asked {
    fn began(&self, tv: &str, operation: &str) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let asked = all.entry(tv.to_owned()).or_default();
        asked.push_back(operation.to_owned());
        if asked.len() > REMEMBERED {
            asked.pop_front();
        }
    }

    fn take(&self, tv: &str) -> VecDeque<String> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(tv).unwrap_or_default()
    }
}

pub(in crate::api) fn lent<S: Services>(
    db: &Connection,
    tv: Option<&str>,
    by_use: bool,
) -> wordperch_store::Result<()> {
    let Some(tv) = tv else {
        return Ok(());
    };
    match S::AccountsDisplay::lends_ai(db, tv)? {
        Some(Lent::Nothing) => Err(Error::Failure(TV_OFF)),
        Some(Lent::Plans) if by_use => Err(Error::Failure(TV_BY_USE_OFF)),
        Some(Lent::Plans | Lent::Everything) => Ok(()),
        None => Err(Error::Failure("sign_in_required")),
    }
}

pub(in crate::api) async fn may_ask<S: Services>(
    api: &Arc<Api<S>>,
    tv: Option<&str>,
    by_use: bool,
) -> Result<(), Stop> {
    let Some(tv) = tv.map(str::to_owned) else {
        return Ok(());
    };
    Ok(api
        .db(move |store| store.read(|db| lent::<S>(db, Some(&tv), by_use)))
        .await?)
}

pub(in crate::api) async fn begin<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    operation: &str,
    by_use: bool,
) -> Result<(), Stop> {
    if let Some(tv) = &reader.device {
        api.live.lent.began(tv, operation);
    }
    may_ask(api, reader.device.as_deref(), by_use).await
}

pub(in crate::api) async fn starts_on<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Option<bool> {
    let who = reader.to_owned();
    let permitted = api.db(move |store| store.read(|db| person_may::<S>(db, &who, Through::App, Permission::UseAi)));
    if !permitted.await.ok()? {
        return None;
    }
    Some(on_a_plan(api, reader).await)
}

async fn on_a_plan<S: Services>(api: &Arc<Api<S>>, reader: &str) -> bool {
    let Ok(routes) = running::routes_for(api, reader).await else {
        return false;
    };
    let mut connected = Vec::new();
    for route in routes {
        if matches!(route.connections().status(reader).await, Ok(AccountStatus::Connected)) {
            connected.push(route.entry().method);
        }
    }
    plans_only(&connected)
}

fn plans_only(connected: &[&str]) -> bool {
    !connected.is_empty() && !connected.contains(&KEY)
}

pub(super) async fn lend<S: Services>(api: &Arc<Api<S>>, call: &mut Call, device: String) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let DisplayAi { on, by_use } = call.json(200, "invalid_display_request").await?;
    let tv = device.clone();
    let (reader, lent) = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                let lent = S::AccountsDisplay::lend_ai(tx, &grant.id, &tv, Lending { on, by_use }, now)?;
                Ok((grant.id, lent))
            })
        })
        .await?;
    if lent != Lent::Everything {
        stop(api, &reader, &device, lent).await;
    }
    api.live.asked(&device);
    api.live.told(&reader);
    Ok(no_content())
}

pub(in crate::api) async fn connected<S: Services>(api: &Arc<Api<S>>, reader: &str) {
    let who = reader.to_owned();
    let tvs = api.db(move |store| store.read(|db| S::AccountsDisplay::lending_ai(db, &who)));
    for (tv, _) in tvs.await.unwrap_or_default() {
        api.live.asked(&tv);
    }
    api.live.told(reader);
}

fn goes_on(lent: Lent, spending: &[String], provider: Option<&TaskProvider>) -> bool {
    lent == Lent::Plans && provider.is_some_and(|provider| provider.free || !spending.contains(&provider.id))
}

async fn stop<S: Services>(api: &Arc<Api<S>>, reader: &str, tv: &str, lent: Lent) {
    let asked = api.live.lent.take(tv);
    if asked.is_empty() {
        return;
    }
    let Ok(ids) = super::super::ai::account_ids(api, reader).await else {
        return;
    };
    let Ok(threads) = api.threads() else {
        return;
    };
    let Ok(routes) = running::routes_for(api, reader).await else {
        return;
    };
    let by_use = routes.iter().filter(|route| route.declaration().payer == PAID_BY_USE);
    let spending: Vec<String> = by_use.map(|route| route.choice_id()).collect();
    let reader = reader.to_owned();
    let (server, tv) = (Arc::clone(api), tv.to_owned());
    let stopping = api.db(move |_| {
        let tasks = threads.tasks();
        for operation in &asked {
            if tasks.running(operation).is_none() {
                continue;
            }
            let provider = tasks.get(&reader, operation)?.and_then(|task| task.provider);
            if goes_on(lent, &spending, provider.as_ref()) {
                server.live.lent.began(&tv, operation);
                continue;
            }
            let accounts = super::super::ai::accounts::<S>(reader.clone(), ids.clone());
            threads.stop_task(&reader, operation, &accounts)?;
            tasks.cancel(&reader, operation)?;
        }
        Ok(())
    });
    if let Err(error) = stopping.await {
        tracing::warn!(%error, "an answer a TV had asked for could not be stopped");
    }
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
