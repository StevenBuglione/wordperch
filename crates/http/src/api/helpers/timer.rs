use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_creations_api::run::{Because, Language};
use wordperch_helpers_api::{Cause, Due, Fate, Happened, Helpers as _, Message, Outcome, Settle, Settled, limits};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::inbox::{Inbox as _, Post};
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Connection, Result, Store, now};

use super::Opened;
use super::diary;
use super::pages::{Made, zone};
use crate::Services;
use crate::api::account::Stop;
use crate::api::browse::DEFAULT_WPM;
use crate::api::changes::Change;
use crate::api::{Api, catalog, diagnostics, served};

const LOOK: Duration = Duration::from_secs(30);
const AT_ONCE: usize = 200;
const LONGEST: Duration = Duration::from_secs(5);

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            if !api.serves_books().await {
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

type ByReader = Vec<(String, Vec<Cause>)>;

fn by_reader(due: Vec<Due>, happened: Vec<Happened>) -> ByReader {
    let due = due.into_iter().map(|due| (due.principal.clone(), Cause::Time(due)));
    let happened = happened
        .into_iter()
        .map(|happened| (happened.principal.clone(), Cause::Event(happened)));
    let mut readers = ByReader::new();
    for (principal, cause) in due.chain(happened) {
        match readers.iter_mut().find(|(known, _)| *known == principal) {
            Some((_, all)) => all.push(cause),
            None => readers.push((principal, vec![cause])),
        }
    }
    readers
}

pub(in crate::api) async fn round<S: Services>(api: &Arc<Api<S>>, now: i64) -> Result<()> {
    let (due, happened) = api
        .db(move |store| {
            store.read(|db| {
                Ok((
                    S::Helpers::due(db, now, AT_ONCE)?,
                    S::Helpers::happened(db, now, AT_ONCE)?,
                ))
            })
        })
        .await?;
    for (principal, causes) in by_reader(due, happened) {
        let reached = reach(api, &principal, (Through::App, Permission::ReadLibrary)).await;
        let reader = principal.clone();
        let ran = api
            .db(move |store| match reached {
                Ok(opened) => every::<S>(store, &opened, &causes, now),
                Err(_) => store
                    .write(|tx| S::Helpers::later(tx, &principal, now + limits::RETRY))
                    .map(|()| false),
            })
            .await?;
        if ran {
            let _nobody_waits = api.live.changed(&reader, Change::Shelf);
        }
    }
    Ok(())
}

pub(super) async fn reach<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    (through, permission): (Through, Permission),
) -> std::result::Result<Opened, Stop> {
    let reader = catalog::on_behalf(api, principal, through, permission).await?;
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

struct Causing<'a> {
    helper: &'a str,
    principal: &'a str,
    rule: &'a str,
}

fn causing(cause: &Cause) -> Option<Causing<'_>> {
    let (helper, principal, rule) = match cause {
        Cause::Time(due) => (&due.helper, &due.principal, &due.rule),
        Cause::Event(happened) => (&happened.helper, &happened.principal, &happened.rule),
        Cause::Press { .. } => return None,
    };
    Some(Causing {
        helper,
        principal,
        rule,
    })
}

fn tried<S: Services>(db: &Connection, opened: &Opened, cause: &Cause, now: i64) -> Result<Option<Turn>> {
    let Some(causing) = causing(cause) else {
        return Ok(None);
    };
    let Some(helper) = S::Helpers::one(db, causing.principal, causing.helper)? else {
        return Ok(None);
    };
    let at_once = |outcome| Turn {
        version: helper.version,
        outcome,
        took_ms: 0,
    };
    let started = Instant::now();
    let zone = zone::<S>(db, causing.principal)?;
    let day = match cause {
        Cause::Time(due) if S::Helpers::fate(db, due, now)? == Fate::Missed => {
            return Ok(Some(at_once(Outcome::Missed)));
        }
        Cause::Time(due) => due.day,
        Cause::Event(_) | Cause::Press { .. } => zone.day_of(now),
    };
    let here = opened.here::<S>(db, &zone, day);
    let because = match cause {
        Cause::Event(happened) => match here.own.happened(&happened.kind, &happened.book)? {
            Some(row) => Because::Event(row),
            None => return Ok(Some(at_once(Outcome::Ran(Vec::new())))),
        },
        Cause::Time(_) | Cause::Press { .. } => Because::Time,
    };
    let kept = S::Helpers::kept(db, causing.helper)?;
    let outcome = match Made::of::<S>(&helper) {
        Ok(made) => here.outcome(made.said(), causing.rule, &kept, because)?,
        Err(_) => Outcome::Failed,
    };
    let took = started.elapsed();
    Ok(Some(Turn {
        version: helper.version,
        outcome: if took > LONGEST { Outcome::Failed } else { outcome },
        took_ms: i64::try_from(took.as_millis()).unwrap_or(i64::MAX),
    }))
}

fn tell<S: Services>(db: &Connection, helper: &str, principal: &str, message: &Message, now: i64) -> Result<()> {
    let source = format!("helper:{helper}");
    let post = Post {
        principal,
        kind: "helper",
        title: &message.title,
        body: &message.body,
        told: None,
        source: &source,
        book: message.book.as_deref(),
        spoiler_chapter: None,
    };
    S::LibraryInbox::post(db, &post, now)
}

fn every<S: Services>(store: &Store, opened: &Opened, causes: &[Cause], now: i64) -> Result<bool> {
    let turns: Vec<_> = causes.iter().map(|one| turn::<S>(store, opened, one, now)).collect();
    let ran = turns.iter().any(|turn| matches!(turn, Ok(true)));
    let failed = turns.iter().filter(|turn| turn.is_err()).count();
    if failed == 0 {
        return Ok(ran);
    }
    tracing::warn!(failed, "helpers of a reader are tried again later");
    let principal = &opened.reader.grant.id;
    store.write(|tx| S::Helpers::later(tx, principal, now + limits::RETRY))?;
    Ok(ran)
}

fn turn<S: Services>(store: &Store, opened: &Opened, cause: &Cause, now: i64) -> Result<bool> {
    let Some(causing) = causing(cause) else {
        return Ok(false);
    };
    let Some(turn) = store.read(|db| tried::<S>(db, opened, cause, now))? else {
        return Ok(false);
    };
    let settle = Settle {
        helper: causing.helper,
        principal: causing.principal,
        version: turn.version,
        cause,
        outcome: turn.outcome,
        took_ms: turn.took_ms,
        now,
        wrote: None,
    };
    store.write(|tx| match diary::settle::<S>(tx, opened.language, settle)? {
        Ok(Settled::Now { message, .. }) => {
            if let Some(message) = message {
                tell::<S>(tx, causing.helper, causing.principal, &message, now)?;
            }
            Ok(true)
        }
        Ok(Settled::Before { .. } | Settled::Quiet) | Err(_) => Ok(false),
    })
}
