use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_creations_api::run::{Because, Language};
use wordperch_helpers_api::{Cause, Due, Fate, Helpers as _, Message, Outcome, Settle, Settled, limits};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::inbox::{Inbox as _, Post};
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Connection, Result, Store, now};

use super::Opened;
use super::pages::{Made, zone};
use crate::Services;
use crate::api::account::Stop;
use crate::api::browse::DEFAULT_WPM;
use crate::api::{Api, catalog, diagnostics, served};

const LOOK: Duration = Duration::from_secs(30);
const AT_ONCE: usize = 200;
const LONGEST: Duration = Duration::from_secs(5);

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            if !api.serves_library().await {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            if diagnostics::round("helpers", round(&api, now())).await.is_err() {
                tracing::warn!("the helpers' round failed");
            }
            tokio::time::sleep(LOOK).await;
        }
    });
}

pub(in crate::api) async fn round<S: Services>(api: &Arc<Api<S>>, now: i64) -> Result<()> {
    let due = api
        .db(move |store| store.read(|db| S::Helpers::due(db, now, AT_ONCE)))
        .await?;
    let mut readers: Vec<(String, Vec<Due>)> = Vec::new();
    for one in due {
        match readers.iter_mut().find(|(principal, _)| *principal == one.principal) {
            Some((_, all)) => all.push(one),
            None => readers.push((one.principal.clone(), vec![one])),
        }
    }
    for (principal, due) in readers {
        let reached = reach(api, &principal).await;
        api.db(move |store| match reached {
            Ok(opened) => every::<S>(store, &opened, &due, now),
            Err(_) => store.write(|tx| S::Helpers::later(tx, &principal, now + limits::RETRY)),
        })
        .await?;
    }
    Ok(())
}

async fn reach<S: Services>(api: &Arc<Api<S>>, principal: &str) -> std::result::Result<Opened, Stop> {
    let reader = catalog::on_behalf(api, principal, Through::App, Permission::ReadLibrary).await?;
    let mut view = catalog::combined(api, &reader).await?.view();
    let principal = principal.to_owned();
    let (told, known) = api
        .db(move |store| {
            store.read(|db| {
                let mut known = Vec::with_capacity(view.sources.len());
                for source in view.sources.drain(..) {
                    let ready = source.connection == wordperch_folders_api::NATIVE
                        || S::LibraryCatalogSync::browsable(db, &principal, &source.connection, source.age)?;
                    known.extend(ready.then_some(source));
                }
                Ok((S::Helpers::reader(db, &principal)?, known))
            })
        })
        .await?;
    if known.is_empty() {
        return Err(served::unavailable());
    }
    let view = View {
        sources: known,
        by_key: false,
    };
    Ok(Opened {
        reader,
        view,
        language: told.language.unwrap_or(Language::English),
        pace: told.pace.unwrap_or(DEFAULT_WPM),
        asked_pace: told.pace,
    })
}

struct Turn {
    version: i64,
    outcome: Outcome,
    took_ms: i64,
}

fn tried<S: Services>(db: &Connection, opened: &Opened, due: &Due, now: i64) -> Result<Option<Turn>> {
    let Some(helper) = S::Helpers::one(db, &due.principal, &due.helper)? else {
        return Ok(None);
    };
    if S::Helpers::fate(db, due, now)? == Fate::Missed {
        return Ok(Some(Turn {
            version: helper.version,
            outcome: Outcome::Missed,
            took_ms: 0,
        }));
    }
    let started = Instant::now();
    let zone = zone::<S>(db, &due.principal)?;
    let here = opened.here::<S>(db, &zone, due.day);
    let kept = S::Helpers::kept(db, &due.helper)?;
    let outcome = match Made::of::<S>(&helper) {
        Ok(made) => here.outcome(made.said(), &due.rule, &kept, Because::Time)?,
        Err(_) => Outcome::Failed,
    };
    let took = started.elapsed();
    Ok(Some(Turn {
        version: helper.version,
        outcome: if took > LONGEST { Outcome::Failed } else { outcome },
        took_ms: i64::try_from(took.as_millis()).unwrap_or(i64::MAX),
    }))
}

fn tell<S: Services>(db: &Connection, due: &Due, message: &Message, now: i64) -> Result<()> {
    let source = format!("helper:{}", due.helper);
    let post = Post {
        principal: &due.principal,
        kind: "helper",
        title: &message.title,
        body: &message.body,
        source: &source,
        book: message.book.as_deref(),
        spoiler_chapter: None,
    };
    S::LibraryInbox::post(db, &post, now)
}

fn every<S: Services>(store: &Store, opened: &Opened, due: &[Due], now: i64) -> Result<()> {
    let failed = due
        .iter()
        .filter(|one| turn::<S>(store, opened, one, now).is_err())
        .count();
    if failed == 0 {
        return Ok(());
    }
    tracing::warn!(failed, "helpers of a reader are tried again later");
    let principal = &opened.reader.grant.id;
    store.write(|tx| S::Helpers::later(tx, principal, now + limits::RETRY))
}

fn turn<S: Services>(store: &Store, opened: &Opened, due: &Due, now: i64) -> Result<()> {
    let Some(turn) = store.read(|db| tried::<S>(db, opened, due, now))? else {
        return Ok(());
    };
    let cause = Cause::Time(due.clone());
    let settle = Settle {
        helper: &due.helper,
        principal: &due.principal,
        version: turn.version,
        cause: &cause,
        outcome: turn.outcome,
        took_ms: turn.took_ms,
        now,
    };
    store.write(|tx| match S::Helpers::settle(tx, &settle)? {
        Ok(Settled::Now {
            message: Some(message), ..
        }) => tell::<S>(tx, due, &message, now),
        Ok(Settled::Now { message: None, .. } | Settled::Before { .. }) | Err(_) => Ok(()),
    })
}
