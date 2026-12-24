use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use wordperch_intelligence_api::tasks::model::{Status, StepKind, Task, TaskKind};
use wordperch_intelligence_api::tasks::store::{Handle as _, Tasks as _};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_notebook_api::{Notebook as _, Packet};
use wordperch_reading_api::position::{Position as _, Stopped};
use wordperch_store::{Error, Result, Store, now};

use super::Api;
use super::account::Stop;
use super::ai::space::{ai_on, settle};
use crate::hosts::Handle;
use crate::{Ports, Services};

mod filing;
pub(super) mod trial;
pub(super) mod whole;

use filing::{Filing, PRIVATE, Work, a_trial, chosen, filed, next_try, starting, whole_book};

pub(super) const KIND: &str = wordperch_jobs_api::kinds::NOTEBOOK_TIDY.id;
const TITLE: &str = "Tidy notes";
const POLL: Duration = Duration::from_mins(1);
const QUIET: i64 = 15 * 60;
const LATEST: i64 = 2 * 24 * 60 * 60;
const SHARE: Share<'static> = Share { kind: KIND, prefix: "" };

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    if !api.config.intelligence.tidying {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        api.queue.started().await;
        loop {
            tokio::time::sleep(POLL).await;
            if let Err(error) = round(&api, now()).await {
                tracing::warn!(%error, "Notes could not be tidied");
            }
        }
    });
}

async fn round<S: Services>(api: &Arc<Api<S>>, now: i64) -> Result<()> {
    api.db(move |store| offer::<S>(store, now)).await?;
    worked(api, SHARE, now).await?;
    api.db(move |store| whole::offer::<S>(store, now)).await?;
    worked(api, whole::SHARE, now).await
}

async fn worked<S: Services>(api: &Arc<Api<S>>, share: Share<'static>, now: i64) -> Result<()> {
    while let Some(run) = claimed(api, share, now).await? {
        let ended = match tidied(api, &run, share.kind, now).await {
            Ok(()) => ("done", None),
            Err(error) => {
                tracing::warn!(%error, "Tidying notes stopped");
                ("failed", Some("unexpected_error"))
            }
        };
        api.db(move |store| store.write(|tx| Ok(S::Jobs::finish(tx, &run, ended.0, ended.1, now)?)))
            .await?;
    }
    Ok(())
}

async fn claimed<S: Services>(api: &Arc<Api<S>>, share: Share<'static>, now: i64) -> Result<Option<Run>> {
    if !api
        .db(move |store| store.read(|db| Ok(S::Jobs::waiting(db, share)?)))
        .await?
    {
        return Ok(None);
    }
    let token = wordperch_crypto::tokens::secret_token().map_err(|error| Error::Random(error.to_string()))?;
    let token = token[..32].to_owned();
    api.db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, share, &token, now)?)))
        .await
}

fn resting<S: Services>(db: &Connection, now: i64) -> Result<Vec<Stopped>> {
    S::ReadingPosition::stopped(db, now - LATEST, now - QUIET)
}

fn offer<S: Services>(store: &Store, now: i64) -> Result<()> {
    for stopped in store.read(|db| resting::<S>(db, now))? {
        let Some(at) = left_something::<S>(store, &stopped, now)? else {
            continue;
        };
        let subject = format!("{}/{}", stopped.reader, stopped.book);
        let id = wordperch_store::uuid()?;
        store.write(|tx| {
            if S::Jobs::wants(tx, KIND, &subject, now - at, now)? {
                let job = Submission {
                    id: &id,
                    kind: KIND,
                    subject: &subject,
                    title: TITLE,
                    principal: None,
                };
                S::Jobs::submit(tx, job, now)?;
            }
            Ok::<(), Error>(())
        })?;
    }
    Ok(())
}

fn left_something<S: Services>(store: &Store, stopped: &Stopped, now: i64) -> Result<Option<i64>> {
    let Stopped { reader, book, at } = stopped;
    if !store.read(|db| ai_on::<S>(db, reader, book))? {
        return Ok(None);
    }
    settle::<S>(store, reader, book, None)?;
    let scraps = store.read(|db| S::Notebook::new_scraps::<Ports<S>>(db, reader, book, now * 1_000))?;
    let newest = scraps.iter().map(|scrap| scrap.created_at / 1_000).max();
    Ok(newest.map(|newest| newest.max(*at)).filter(|last| *last <= now - QUIET))
}

fn prepared<S: Services>(store: &Store, reader: &str, book: &str, now: i64) -> Result<Option<Packet>> {
    let resting = store.read(|db| resting::<S>(db, now))?;
    let stopped = resting
        .iter()
        .find(|stopped| stopped.reader == reader && stopped.book == book);
    let Some(stopped) = stopped else {
        return Ok(None);
    };
    if left_something::<S>(store, stopped, now)?.is_none() {
        return Ok(None);
    }
    store.read(|db| S::Notebook::packet::<Ports<S>>(db, reader, book, now * 1_000))
}

async fn tidied<S: Services>(api: &Arc<Api<S>>, run: &Run, kind: &str, now: i64) -> Result<()> {
    let Some((reader, book)) = run.subject.split_once('/') else {
        return Ok(());
    };
    let _alone = api.tidying.lock().await;
    let ended = async {
        let work = if kind == whole::KIND {
            whole::ready(api, run, now).await?
        } else {
            let (user, about) = (reader.to_owned(), book.to_owned());
            let packet = api.db(move |store| prepared::<S>(store, &user, &about, now)).await?;
            packet.map(Work::Tidy)
        };
        let Some(work) = work else {
            return Ok(());
        };
        let threads = api.threads()?;
        let earlier = threads.tasks().get(reader, work.operation())?;
        if earlier.is_some_and(|task| task.sent.is_some() || !task.status.ended()) {
            return Ok(());
        }
        let Some(choice) = chosen(api, reader, work.book()).await? else {
            return Ok(());
        };
        let start = starting(reader, work.operation(), work.book(), work.heading(), Status::Running);
        let handle = threads.tasks().start(start)?;
        let filing = Filing {
            work,
            choice: &choice,
            now,
        };
        let work = filed(api, &handle, Some(run), reader, filing);
        threads.tasks().run(&handle, work).await
    };
    match ended.await {
        Err(Error::Failure(code)) => {
            tracing::info!(code, "Notes wait for the next time the reader stops");
            Ok(())
        }
        ended => ended,
    }
}

pub(super) async fn again<S: Services>(api: &Arc<Api<S>>, reader: &str, id: String) -> std::result::Result<Task, Stop> {
    let tasks = Arc::clone(api.threads()?.tasks());
    let user = reader.to_owned();
    let next = next_try(&id);
    let (failed, known) = {
        let next = next.clone();
        let tasks = Arc::clone(&tasks);
        api.db(move |_| Ok((tasks.get(&user, &id)?, tasks.get(&user, &next)?)))
            .await?
    };
    let failed = failed.ok_or(Error::Failure("ai_task_not_found"))?;
    let refused = Stop::Fail(Error::Failure("ai_task_not_retryable"));
    let Some(book) = failed
        .book
        .filter(|_| failed.kind == TaskKind::Tidy && failed.retryable && api.config.intelligence.tidying)
    else {
        return Err(refused);
    };
    if let Some(known) = known {
        return Ok(known);
    }
    if a_trial(&failed.title) {
        return trial::again(api, reader, &failed.id, next).await;
    }
    if whole_book(&failed.title) {
        return whole::by_hand(api, reader, book, next).await;
    }
    let mut start = starting(reader, &next, &book, failed.title, Status::Queued);
    start.book_title = failed.book_title;
    let handle = tasks.start(start)?;
    let (api, reader) = (Arc::clone(api), reader.to_owned());
    let (id, user) = (next.clone(), reader.clone());
    let trying = Arc::clone(&tasks);
    tokio::spawn(async move {
        let work = tried_again(&api, &handle, &user, &book, id);
        if let Err(error) = trying.run(&handle, work).await {
            tracing::info!(%error, "Tidying notes again stopped");
        }
    });
    Ok(tasks.get(&reader, &next)?.ok_or(Error::Failure("ai_task_not_found"))?)
}

async fn tried_again<S: Services>(
    api: &Arc<Api<S>>,
    handle: &Arc<Handle<S>>,
    reader: &str,
    book: &str,
    operation: String,
) -> Result<()> {
    let _alone = api.tidying.lock().await;
    handle.running(StepKind::CheckingNotes, "Reading your notes", None);
    let (user, about, at) = (reader.to_owned(), book.to_owned(), now());
    let packet = api
        .db(move |store| {
            if !store.read(|db| ai_on::<S>(db, &user, &about))? {
                return Err(Error::Failure(PRIVATE));
            }
            settle::<S>(store, &user, &about, None)?;
            store.read(|db| S::Notebook::packet::<Ports<S>>(db, &user, &about, at * 1_000))
        })
        .await?;
    let Some(packet) = packet else {
        return Ok(());
    };
    let work = Work::Tidy(packet).under(operation);
    let choice = chosen(api, reader, work.book()).await?;
    let choice = choice.ok_or(Error::Failure("ai_model_required"))?;
    let filing = Filing {
        work,
        choice: &choice,
        now: at,
    };
    filed(api, handle, None, reader, filing).await
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
