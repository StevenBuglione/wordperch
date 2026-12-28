use std::collections::HashMap;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::devices::Devices as _;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_contract::types as t;
use wordperch_core::language::Language;
use wordperch_crypto::aad;
use wordperch_net::service::{Entered, KeyHeader, Reach, Service};
use wordperch_signals::event::AGENT;
use wordperch_signals::record;
use wordperch_store::{Error, now};
use wordperch_telemetry_api::{Collector, Erase, Problem, Records as _, Settings as _};

use super::super::Api;
use super::super::account::{Call, Stop, no_content, ok, sent_from_here};
use super::super::support::{error, language};
use super::{keep, packed, unreadable};
use crate::Services;

const PROBLEMS: u32 = 100;

fn whole(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

#[derive(Default)]
struct Names {
    readers: HashMap<String, Option<String>>,
    devices: HashMap<String, String>,
}

impl Names {
    fn reader<S: Services>(&mut self, db: &Connection, id: &str) -> wordperch_store::Result<Option<String>> {
        if let Some(known) = self.readers.get(id) {
            return Ok(known.clone());
        }
        let name = S::AccountsOwnerReaders::name(db, id)?;
        for device in S::AccountsDevices::list(db, id, None, now())? {
            self.devices.insert(device.id, device.name.unwrap_or_default());
        }
        self.readers.insert(id.to_owned(), name.clone());
        Ok(name)
    }

    fn told<S: Services>(
        &mut self,
        db: &Connection,
        found: Problem,
        language: Language,
    ) -> wordperch_store::Result<t::ServerProblem> {
        let reader = match &found.reader {
            Some(id) => self.reader::<S>(db, id)?,
            None => None,
        };
        let device = found.device.map(|id| {
            if id == AGENT {
                return language.pick("A connected agent", "Un agente conectado").to_owned();
            }
            let name = self.devices.get(&id).filter(|name| !name.is_empty());
            name.cloned().unwrap_or_else(|| {
                language
                    .pick("A device that signed out", "Un dispositivo que cerró sesión")
                    .to_owned()
            })
        });
        Ok(t::ServerProblem {
            id: found.id,
            text: found.text,
            kind: found.kind,
            severity: found.severity,
            count: found.count.into(),
            first: found.first,
            last: found.last,
            device,
            reader,
        })
    }
}

async fn told<S: Services>(api: &Arc<Api<S>>, language: Language) -> Result<Response, Stop> {
    keep::collect(api, false).await?;
    let handle = Arc::clone(api);
    let shown = api
        .db(move |store| {
            let records = handle.records()?;
            let held = records.held(None).map_err(|error| unreadable(&error))?;
            let problems = records
                .problems(None, PROBLEMS, language)
                .map_err(|error| unreadable(&error))?;
            let timings = records.timings().map_err(|error| unreadable(&error))?;
            store.read(|db| {
                let mut names = Names::default();
                let mut development_readers = Vec::new();
                for (reader, _) in S::Telemetry::modes(db, record::now())? {
                    development_readers.extend(names.reader::<S>(db, &reader)?);
                }
                Ok::<_, Error>(t::ServerDiagnostics {
                    problems: problems
                        .into_iter()
                        .map(|found| names.told::<S>(db, found, language))
                        .collect::<wordperch_store::Result<_>>()?,
                    timings: timings
                        .into_iter()
                        .map(|timing| t::ServerTiming {
                            metric: timing.metric,
                            what: timing.what,
                            count: whole(timing.count),
                            failed: whole(timing.failed),
                            average_ms: whole(timing.average_ms),
                            longest_ms: whole(timing.longest_ms),
                        })
                        .collect(),
                    records: whole(held.everyday.saturating_add(held.development)),
                    bytes: whole(held.bytes),
                    paused: held.paused,
                    development_readers,
                    collector: S::Telemetry::collector(db)?.map(|kept| handle.diagnostics.sending.told(kept, language)),
                })
            })
        })
        .await?;
    Ok(ok(&shown))
}

pub(super) async fn shown<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    told(api, language(parts)).await
}

pub(super) async fn problem<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: i64) -> Result<Response, Stop> {
    let language = language(parts);
    keep::collect(api, false).await?;
    let handle = Arc::clone(api);
    let shown = api
        .db(move |store| {
            let records = handle.records()?;
            let found = records.problem(id, language).map_err(|error| unreadable(&error))?;
            let found = found.ok_or(Error::Failure("problem_not_found"))?;
            Ok::<_, Error>(t::ServerProblemDetail {
                problem: store.read(|db| Names::default().told::<S>(db, found.problem, language))?,
                codes: found
                    .codes
                    .into_iter()
                    .map(|(code, count)| t::ProblemCode {
                        code,
                        count: count.into(),
                    })
                    .collect(),
                places: found.places,
                app_version: found.app,
                system: found.system,
                model: found.model,
                server_version: found.server,
                before: found
                    .before
                    .into_iter()
                    .map(|step| t::ProblemStep {
                        at: step.at,
                        text: step.text,
                        code: step.code,
                    })
                    .collect(),
            })
        })
        .await?;
    Ok(ok(&shown))
}

pub(super) async fn delete<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let handle = Arc::clone(api);
    api.db(move |_| {
        let records = handle.records()?;
        records.erase(Erase::Everything).map_err(|error| unreadable(&error))
    })
    .await?;
    Ok(no_content())
}

pub(super) async fn file<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    keep::collect(api, false).await?;
    let handle = Arc::clone(api);
    let bytes = api.db(move |_| packed(&*handle.records()?, None, None)).await?;
    Ok(super::file(bytes))
}

const NEEDS_HTTPS: &str = "collector_needs_https";

fn unusable(address: &str) -> &'static str {
    let secure = address
        .trim()
        .strip_prefix("http://")
        .map(|rest| format!("https://{rest}"));
    let only_plain = secure.is_some_and(|address| {
        let entered = Entered {
            address: &address,
            ..Entered::default()
        };
        Service::new(&entered).is_ok()
    });
    if only_plain { NEEDS_HTTPS } else { "invalid_collector" }
}

pub(super) async fn collect<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let input: t::TelemetryCollectorInput = call.json(8_000, "invalid_collector").await?;
    let key = input.key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    let entered = Entered {
        address: &input.address,
        key,
        header: KeyHeader::Bearer,
        ca: None,
    };
    let refused = |code| Stop::Reply(error(StatusCode::BAD_REQUEST, code));
    if input.address.len() > 500 {
        return Err(refused("invalid_collector"));
    }
    let service = Service::new(&entered).map_err(|_| refused(unusable(&input.address)))?;
    match service.reach().await {
        Reach::Fine => {}
        Reach::OnTheInternet => return Err(refused(NEEDS_HTTPS)),
        Reach::NotFound => return Err(refused("collector_not_found")),
    }
    let sealed_key = match key {
        None => None,
        Some(key) => {
            let aead = api
                .aead()
                .ok_or(Stop::Fail(Error::Failure("diagnostics_unavailable")))?;
            let sealed = aead
                .encrypt(key.as_bytes(), aad::TELEMETRY_COLLECTOR_KEY)
                .map_err(|_| Stop::Fail(Error::Failure("diagnostics_unavailable")))?;
            Some(sealed)
        }
    };
    let kept = Collector {
        address: input.address.trim().trim_end_matches('/').to_owned(),
        sealed_key,
        since: record::now(),
    };
    api.db(move |store| store.write(|tx| Ok::<_, Error>(S::Telemetry::keep_collector(tx, &kept)?)))
        .await?;
    keep::refresh(api).await?;
    told(api, language(&call.parts)).await
}

pub(super) async fn stop<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    api.db(|store| store.write(|tx| Ok::<_, Error>(S::Telemetry::drop_collector(tx).map(drop)?)))
        .await?;
    keep::refresh(api).await?;
    told(api, language(parts)).await
}
