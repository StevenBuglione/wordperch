use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types as t;
use wordperch_signals::record;
use wordperch_telemetry_api::{Erase, Records as _, Settings as _};

use super::super::Api;
use super::super::account::{Stop, act, no_content, ok, token};
use super::super::signed_in::{sent_origin, session_token};
use super::super::support::{error, query};
use super::{keep, packed, unreadable};
use crate::Services;

async fn reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    session_token::<S>(parts)?;
    let token = token(api, parts, false).await?;
    act(api, token, false, false, |_, grant, _| Ok(grant.id.clone())).await
}

fn whole(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

async fn told<S: Services>(api: &Arc<Api<S>>, reader: String) -> Result<Response, Stop> {
    let handle = Arc::clone(api);
    let (mode, held) = api
        .db(move |store| {
            let mode =
                store.read(|db| Ok::<_, wordperch_store::Error>(S::Telemetry::mode(db, &reader, record::now())?))?;
            let fixed = wordperch_signals::development(&reader).is_some() && mode.is_none();
            let held = handle
                .records()?
                .held(Some(&reader))
                .map_err(|error| unreadable(&error))?;
            Ok(((mode, fixed), held))
        })
        .await?;
    let (mode, fixed) = mode;
    Ok(ok(&t::ReaderDiagnostics {
        development: t::DevelopmentMode {
            on: mode.is_some() || fixed,
            until: mode.filter(|_| !fixed).map(|mode| mode.until),
            fixed,
        },
        everyday_records: whole(held.everyday),
        development_records: whole(held.development),
        oldest: held.oldest,
    }))
}

pub(super) async fn shown<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = reader(api, parts).await?;
    told(api, reader).await
}

async fn erased<S: Services>(api: &Arc<Api<S>>, reader: String, everything: bool) -> Result<(), Stop> {
    let handle = Arc::clone(api);
    Ok(api
        .db(move |_| {
            let what = if everything {
                Erase::Reader(&reader)
            } else {
                Erase::Development(&reader)
            };
            handle.records()?.erase(what).map_err(|error| unreadable(&error))
        })
        .await?)
}

pub(super) async fn delete<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let reader = reader(api, parts).await?;
    erased(api, reader, true).await?;
    Ok(no_content())
}

pub(super) async fn develop<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let reader = reader(api, parts).await?;
    let on = reader.clone();
    api.db(move |store| {
        store.write(|tx| Ok::<_, wordperch_store::Error>(S::Telemetry::turn_on(tx, &on, record::now()).map(drop)?))
    })
    .await?;
    keep::refresh(api).await?;
    told(api, reader).await
}

pub(super) async fn end<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_origin(api, parts)?;
    let delete = match query(&parts.uri, "delete").as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_request"))),
    };
    let reader = reader(api, parts).await?;
    let off = reader.clone();
    api.db(move |store| store.write(|tx| Ok::<_, wordperch_store::Error>(S::Telemetry::turn_off(tx, &off).map(drop)?)))
        .await?;
    keep::refresh(api).await?;
    if delete {
        erased(api, reader.clone(), false).await?;
    }
    if wordperch_signals::development(&reader).is_some() {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "development_mode_fixed")));
    }
    told(api, reader).await
}

pub(super) async fn file<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = reader(api, parts).await?;
    keep::collect(api, false).await?;
    let handle = Arc::clone(api);
    let bytes = api
        .db(move |_| packed(&*handle.records()?, Some(&reader), Some(&reader)))
        .await?;
    Ok(super::file(bytes))
}
