use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::display::Display as _;
use wordperch_contract::types::DisplayAi;
use wordperch_intelligence_api::tasks::problems::TV_OFF;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_permissions_api::{Permission, Through};
use wordperch_providers_api::AccountStatus;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::routes::AccountRoute as _;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::access::person_may;
use super::super::account::{Call, Stop, no_content};
use super::super::catalog::Reader;
use super::super::running;
use super::super::signed_in::{person, sent_origin, session_token};
use crate::Services;

const PAID_BY_USE: &str = "api_key";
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

pub(in crate::api) fn lent<S: Services>(db: &Connection, tv: Option<&str>) -> wordperch_store::Result<()> {
    let Some(tv) = tv else {
        return Ok(());
    };
    match S::AccountsDisplay::lends_ai(db, tv)? {
        Some(true) => Ok(()),
        Some(false) => Err(Error::Failure(TV_OFF)),
        None => Err(Error::Failure("sign_in_required")),
    }
}

pub(in crate::api) async fn may_ask<S: Services>(api: &Arc<Api<S>>, tv: Option<&str>) -> Result<(), Stop> {
    let Some(tv) = tv.map(str::to_owned) else {
        return Ok(());
    };
    Ok(api.db(move |store| store.read(|db| lent::<S>(db, Some(&tv)))).await?)
}

pub(in crate::api) async fn begin<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    operation: &str,
) -> Result<(), Stop> {
    if let Some(tv) = &reader.device {
        api.live.lent.began(tv, operation);
    }
    may_ask(api, reader.device.as_deref()).await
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
    !connected.is_empty() && !connected.contains(&PAID_BY_USE)
}

pub(super) async fn lend<S: Services>(api: &Arc<Api<S>>, call: &mut Call, device: String) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let DisplayAi { on } = call.json(200, "invalid_display_request").await?;
    let tv = device.clone();
    let reader = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                S::AccountsDisplay::lend_ai(tx, &grant.id, &tv, on, now)?;
                Ok(grant.id)
            })
        })
        .await?;
    if !on {
        stop(api, &reader, &device).await;
    }
    api.live.asked(&device);
    api.live.told(&reader);
    Ok(no_content())
}

async fn stop<S: Services>(api: &Arc<Api<S>>, reader: &str, tv: &str) {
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
    let reader = reader.to_owned();
    let stopping = api.db(move |_| {
        let tasks = threads.tasks();
        for operation in asked.iter().filter(|id| tasks.running(id).is_some()) {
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
