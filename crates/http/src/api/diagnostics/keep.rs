use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_contract::types as t;
use wordperch_crypto::aad;
use wordperch_jobs_api::Queue as _;
use wordperch_library_api::events::Events as _;
use wordperch_net::service::{Entered, KeyHeader, Request, Service, ServiceError};
use wordperch_signals::hub::{self, Forget};
use wordperch_signals::record;
use wordperch_store::Error;
use wordperch_telemetry_api::{Batch, Collector, Gauges, Records as _, Settings as _};

use super::super::Api;
use super::unreadable;
use crate::Services;

const EVERY: Duration = Duration::from_secs(5);
const MINUTE: u32 = 12;
const HOUR: u32 = 60 * MINUTE;
const WAITING: usize = 32;
const TRIES: u32 = 4;

#[derive(Debug, Clone)]
struct Target {
    since: i64,
    service: Service,
}

#[derive(Debug, Default)]
struct Outbox {
    target: Option<Target>,
    waiting: VecDeque<(&'static str, Vec<u8>)>,
    sent_at: Option<i64>,
    problem: Option<&'static str>,
}

#[derive(Debug, Default)]
pub(super) struct Sending {
    outbox: Mutex<Outbox>,
    wake: Notify,
    ticks: AtomicU32,
}

impl Sending {
    fn outbox(&self) -> MutexGuard<'_, Outbox> {
        self.outbox.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn told(&self, kept: Collector) -> t::TelemetryCollector {
        let outbox = self.outbox();
        t::TelemetryCollector {
            address: kept.address,
            has_key: kept.sealed_key.is_some(),
            sent_at: outbox.sent_at,
            problem: outbox.problem.map(str::to_owned),
        }
    }

    fn aim(&self, target: Option<Target>) {
        let mut outbox = self.outbox();
        if outbox.target.as_ref().map(|t| t.since) == target.as_ref().map(|t| t.since) {
            return;
        }
        hub::export(target.is_some());
        *outbox = Outbox {
            target,
            ..Outbox::default()
        };
    }

    fn queue(&self, batch: Batch) {
        let mut outbox = self.outbox();
        if outbox.target.is_none() {
            return;
        }
        outbox.waiting.extend(batch.parts());
        while outbox.waiting.len() > WAITING {
            outbox.waiting.pop_front();
        }
        drop(outbox);
        self.wake.notify_one();
    }

    fn next(&self) -> Option<(Target, &'static str, Vec<u8>)> {
        let mut outbox = self.outbox();
        let target = outbox.target.clone()?;
        let (path, body) = outbox.waiting.pop_front()?;
        Some((target, path, body))
    }

    fn ended(&self, target: &Target, result: Result<(), &'static str>) {
        let mut outbox = self.outbox();
        if outbox.target.as_ref().map(|t| t.since) != Some(target.since) {
            return;
        }
        if result.is_ok() {
            outbox.sent_at = Some(record::now());
        }
        outbox.problem = result.err();
    }
}

enum Unsent {
    Again(&'static str, Duration),
    Never(&'static str),
}

async fn post(service: &Service, path: &'static str, body: Vec<u8>, rest: Duration) -> Result<(), Unsent> {
    let request = Request {
        method: "POST",
        path,
        content_type: Some("application/json"),
        body,
    };
    match service.send(request).await {
        Ok(reply) => match reply.status() {
            200..=299 => Ok(()),
            429 | 502..=504 => {
                let asked = reply.retry_after().map(|s| Duration::from_secs(s.min(60).into()));
                Err(Unsent::Again("The collector is busy.", asked.unwrap_or(rest)))
            }
            _ => Err(Unsent::Never("The collector refused what the server sent.")),
        },
        Err(ServiceError::KeyRejected) => Err(Unsent::Never("The collector refused the key.")),
        Err(ServiceError::Refused(_)) => Err(Unsent::Never(
            "The collector's address now leads to the internet. Enter one that starts with https://.",
        )),
        Err(ServiceError::Timeout) => Err(Unsent::Again("The collector took too long.", rest)),
        Err(ServiceError::Failed(_)) => Err(Unsent::Again("The collector couldn't be reached.", rest)),
    }
}

async fn deliver(service: &Service, path: &'static str, body: &[u8]) -> Result<(), &'static str> {
    let mut last = "The collector couldn't be reached.";
    for attempt in 0..TRIES {
        match post(service, path, body.to_vec(), Duration::from_secs(1 << (2 * attempt))).await {
            Ok(()) => return Ok(()),
            Err(Unsent::Never(why)) => return Err(why),
            Err(Unsent::Again(why, rest)) => {
                last = why;
                if attempt + 1 < TRIES {
                    tokio::time::sleep(rest).await;
                }
            }
        }
    }
    Err(last)
}

fn target<S: Services>(api: &Api<S>, kept: Collector) -> Option<Target> {
    let key = match kept.sealed_key {
        None => None,
        Some(sealed) => {
            let opened = api.aead()?.decrypt(&sealed, aad::TELEMETRY_COLLECTOR_KEY).ok()?;
            Some(zeroize::Zeroizing::new(String::from_utf8(opened).ok()?))
        }
    };
    let service = Service::new(&Entered {
        address: &kept.address,
        key: key.as_ref().map(|key| key.as_str()),
        header: KeyHeader::Bearer,
        ca: None,
    })
    .ok()?;
    Some(Target {
        since: kept.since,
        service,
    })
}

pub(super) async fn refresh<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let handle = Arc::clone(api);
    api.db(move |store| {
        store.read(|db| {
            let mut modes: Vec<(String, i64)> = S::Telemetry::modes(db, record::now())?
                .into_iter()
                .map(|(reader, mode)| (reader, mode.until))
                .collect();
            if handle.config.development_mode {
                let owners = S::AccountsAdminTrust::linked_accounts(db)?;
                modes.retain(|(reader, _)| !owners.contains(reader));
                modes.extend(owners.into_iter().map(|reader| (reader, i64::MAX)));
            }
            hub::develop(modes);
            let kept = S::Telemetry::collector(db)?;
            let known = handle.diagnostics.sending.outbox().target.as_ref().map(|t| t.since);
            if kept.as_ref().map(|kept| kept.since) != known {
                handle
                    .diagnostics
                    .sending
                    .aim(kept.and_then(|kept| target(&handle, kept)));
            }
            Ok(())
        })
    })
    .await
}

pub(super) async fn collect<S: Services>(api: &Arc<Api<S>>, measured: bool) -> wordperch_store::Result<()> {
    let handle = Arc::clone(api);
    let batch = api
        .db(move |store| {
            let free = super::super::readers::disk(&handle.config.state)
                .and_then(|(used, total)| u64::try_from(total - used).ok());
            let queued = if measured {
                Some(store.read(|db| Ok::<_, Error>(S::Jobs::queued(db)?))?)
            } else {
                None
            };
            handle
                .records()?
                .collect(record::now(), Gauges { free, queued })
                .map_err(|error| unreadable(&error))
        })
        .await?;
    if let Some(batch) = batch {
        api.diagnostics.sending.queue(batch);
    }
    Ok(())
}

async fn sweep<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    let handle = Arc::clone(api);
    api.db(move |store| {
        let records = handle.records()?;
        records.sweep(record::now()).map_err(|error| unreadable(&error))?;
        let named = records.named().map_err(|error| unreadable(&error))?;
        let gone = store.read(|db| Ok::<_, Error>(S::Telemetry::gone(db, &named)?))?;
        for reader in gone.readers {
            hub::forget(Forget::Reader(reader));
        }
        for (reader, thread) in gone.threads {
            hub::forget(Forget::Thread { reader, thread });
        }
        Ok(())
    })
    .await
}

async fn round<S: Services>(api: &Arc<Api<S>>, pressed: bool) -> wordperch_store::Result<()> {
    let tick = api.diagnostics.sending.ticks.fetch_add(1, Ordering::Relaxed);
    let minute = tick.is_multiple_of(MINUTE);
    if minute {
        refresh(api).await?;
    }
    if tick.is_multiple_of(HOUR) {
        sweep(api).await?;
    }
    if minute || pressed || hub::waiting() > 0 {
        collect(api, minute).await?;
    }
    Ok(())
}

impl<S: Services> Api<S> {
    pub(in crate::api) async fn forget_records(self: &Arc<Self>, what: Forget) {
        hub::forget(what);
        if let Err(error) = collect(self, false).await {
            tracing::warn!(%error, "what was recorded could not be deleted yet");
        }
    }

    pub(in crate::api) async fn forget_records_of_book(self: &Arc<Self>, reader: &str, book: String) {
        let named = book.clone();
        let every = self
            .db(move |store| store.read(|db| Ok(S::LibraryEvents::ids_of_book(db, &named)?)))
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "the other names of a book could not be looked up");
                vec![book]
            });
        for book in every {
            let reader = reader.to_owned();
            hub::forget(Forget::Book { reader, book });
        }
    }

    pub(crate) async fn close_records(self: &Arc<Self>) {
        if let Err(error) = collect(self, true).await {
            tracing::warn!(%error, "the server's last records could not be kept");
        }
    }
}

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let handle = Arc::clone(api);
    tokio::spawn(async move {
        handle.queue.started().await;
        let mut pressed = false;
        loop {
            if let Err(error) = round(&handle, pressed).await {
                tracing::warn!(%error, "the server's records could not be kept");
            }
            pressed = tokio::time::timeout(EVERY, hub::pressed()).await.is_ok();
            if pressed {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
    });
    spawn_sender(api);
}

pub(super) fn spawn_sender<S: Services>(api: &Arc<Api<S>>) {
    let handle = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            while let Some((target, path, body)) = handle.diagnostics.sending.next() {
                let result = deliver(&target.service, path, &body).await;
                handle.diagnostics.sending.ended(&target, result);
            }
            handle.diagnostics.sending.wake.notified().await;
        }
    });
}
