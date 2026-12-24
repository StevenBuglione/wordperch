use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_contract::types as t;
use wordperch_core::java::{system_offset, system_zone};
use wordperch_jobs_api::alerts::Alerts as _;
use wordperch_jobs_api::backup::{self, Clock, Origin, Saved};
use wordperch_jobs_api::{Backup as _, Queue as _};
use wordperch_library_api::members::Members as _;
use wordperch_plugins_api::host::Host as _;
use wordperch_reading_api::feedback::Feedback as _;
use wordperch_store::{Error, now};

use super::account::{Private, Stop, finish, ok};
use super::admin_access::trusted;
use super::{Api, alerts};
use crate::Services;

const JOBS_KEPT: i64 = 7 * 86_400;

#[derive(Debug, Clone, Copy)]
pub(super) struct Route;

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    (*method == Method::GET && local == "admin/glance").then_some(Route)
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request) -> Result<Response, Request> {
    let (parts, _) = request.into_parts();
    Ok(finish(Private::After, show(api, &parts).await))
}

fn offset(at: i64) -> i64 {
    system_offset(at).into()
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let t::ServerAlerts { alerts, set_aside } = alerts::fresh(api).await?;
    let served = api.serves_library().await;
    let now = now();
    let (people, books, messages) = api
        .db(move |store| {
            store.read(|db| {
                let people = S::AccountsOwnerReaders::counts(db, now)?;
                let books = S::LibraryMembers::libraries(db, served)?.books();
                Ok::<_, Error>((people, books, S::ReadingFeedback::unread(db)?))
            })
        })
        .await?;
    let devices = trusted(api, parts).await?.map(|devices| devices.len());
    let plugins = match api.plugin_host().await {
        None => 0,
        Some(host) => host
            .list()
            .map_err(|_| Stop::Fail(Error::Internal("the plugins could not be listed")))?
            .len(),
    };
    Ok(ok(&t::ServerGlance {
        alerts,
        set_aside,
        messages,
        people: people.readers,
        invited: people.invited,
        devices: devices.map(|devices| i64::try_from(devices).unwrap_or(i64::MAX)),
        books,
        music_folders: super::music::chosen_folders(api).await.unwrap_or_else(|_| {
            tracing::warn!("The music folders could not be counted");
            None
        }),
        plugins: i64::try_from(plugins).unwrap_or(i64::MAX),
        backups: backups(api, now).await?,
        clock: t::ServerGlanceClock {
            now,
            zone: system_zone(),
            offset: offset(now),
        },
    }))
}

async fn backups<S: Services>(api: &Arc<Api<S>>, now: i64) -> wordperch_store::Result<t::ServerGlanceBackups> {
    let directory = api.config.backups.clone();
    let nightly = api.config.upkeep.nightly_backups;
    let up = i64::try_from(api.started.elapsed().as_secs()).unwrap_or(i64::MAX);
    let age = alerts::age(api, now);
    api.db(move |store| {
        let mut saved = S::Jobs::list_saved(&directory);
        let (running, finished, tried) = store.read(|db| {
            let open = |subject| S::Jobs::open_state(db, backup::KIND, subject);
            Ok::<_, Error>((
                open(backup::SUBJECT)?.is_some() || open(backup::NIGHTLY_SUBJECT)?.is_some(),
                S::Jobs::finished_backup(db)?,
                S::Jobs::tried_nightly(db)?,
            ))
        })?;
        let last = super::backups::newest(&saved);
        let worked = last.max(finished).or_else(|| (age < JOBS_KEPT).then(|| now - age));
        if running {
            saved.push(Saved {
                name: String::new(),
                origin: Origin::Nightly,
                at: now,
                bytes: 0,
            });
        }
        let from = tried.map_or(now, |tried| now.max(tried + backup::NIGHTLY_REST + 1));
        let clock = Clock {
            now: from,
            hour: (from + offset(from)).rem_euclid(86_400) / 3_600,
            up: up + from - now,
        };
        Ok(t::ServerGlanceBackups {
            running,
            last,
            next: nightly.then(|| S::Jobs::next_due(&saved, clock, &offset)),
            missed_nights: worked
                .filter(|_| nightly)
                .map(|worked| S::Jobs::missed_nights(worked, now, &offset)),
        })
    })
    .await
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed and read the database directly")]
mod tests;
