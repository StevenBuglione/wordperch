use std::sync::Arc;

use wordperch_contract::types::BookJournal;
use wordperch_intelligence_api::tasks::model::{Status, StepKind, Task, TaskKind};
use wordperch_intelligence_api::tasks::store::{Handle as _, Tasks as _};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_notebook_api::{Notebook as _, Whole};
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::position::Stopped;
use wordperch_store::{Error, Result, Store, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::ai::space::{ai_on, settle};
use super::filing::{Filing, PRIVATE, Work, chosen, filed, starting, whole_book};
use super::{LATEST, resting};
use crate::hosts::Handle;
use crate::{Ports, Services};

pub(super) const KIND: &str = wordperch_jobs_api::kinds::NOTEBOOK_WHOLE.id;
pub(super) const SHARE: Share<'static> = Share { kind: KIND, prefix: "" };
const TITLE: &str = "Put a finished book on one page";
const NOT_FINISHED: &str = "notebook_book_not_finished";
const NOTHING_KEPT: &str = "notebook_nothing_kept";
pub(super) const OFF: &str = "notebook_pages_not_written_here";

fn finished<S: Services>(store: &Store, now: i64) -> Result<Vec<(Stopped, i64)>> {
    store.read(|db| {
        let mut finished = Vec::new();
        for stopped in resting::<S>(db, now)? {
            let at = S::ReadingMarks::finished_at(db, &stopped.reader, &stopped.book)?;
            if let Some(at) = at.filter(|at| *at >= now - LATEST) {
                finished.push((stopped, at));
            }
        }
        Ok(finished)
    })
}

pub(super) fn offer<S: Services>(store: &Store, now: i64) -> Result<()> {
    for (Stopped { reader, book, .. }, at) in finished::<S>(store, now)? {
        if !store.read(|db| ai_on::<S>(db, &reader, &book))? {
            continue;
        }
        let subject = format!("{reader}/{book}");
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

fn gathered<S: Services>(store: &Store, reader: &str, book: &str) -> Result<Option<Whole>> {
    if !store.read(|db| ai_on::<S>(db, reader, book))? {
        return Err(Error::Failure(PRIVATE));
    }
    settle::<S>(store, reader, book, None)?;
    store.read(|db| {
        let at = S::ReadingMarks::finished_at(db, reader, book)?;
        let at = at.ok_or(Error::Failure(NOT_FINISHED))?;
        S::Notebook::whole::<Ports<S>>(db, reader, book, at)
    })
}

pub(super) async fn ready<S: Services>(api: &Arc<Api<S>>, run: &Run, now: i64) -> Result<Option<Work>> {
    let Some((reader, book)) = run.subject.split_once('/') else {
        return Ok(None);
    };
    let (user, about) = (reader.to_owned(), book.to_owned());
    let whole = api
        .db(move |store| {
            let still = finished::<S>(store, now)?;
            let still = still.iter().any(|(at, _)| at.reader == user && at.book == about);
            if still {
                gathered::<S>(store, &user, &about)
            } else {
                Ok(None)
            }
        })
        .await?;
    Ok(whole.map(Work::Whole))
}

pub(in crate::api) fn offered<S: Services>(
    db: &rusqlite::Connection,
    on: bool,
    reader: &str,
    mut journal: BookJournal,
) -> Result<BookJournal> {
    let ready = on
        && S::ReadingMarks::finished_at(db, reader, &journal.book)?.is_some()
        && ai_on::<S>(db, reader, &journal.book)?;
    journal.can_make_one_page = ready.then_some(true);
    Ok(journal)
}

pub(in crate::api) async fn by_hand<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    book: String,
    id: String,
) -> std::result::Result<Task, Stop> {
    if !api.config.intelligence.tidying {
        return Err(Stop::Fail(Error::Failure(OFF)));
    }
    let tasks = Arc::clone(api.threads()?.tasks());
    let (user, about, asked) = (reader.to_owned(), book.clone(), id.clone());
    let held = Arc::clone(&tasks);
    let (known, whole) = api
        .db(move |store| {
            let known = held.get(&user, &asked)?;
            let known = if known.is_some() {
                known
            } else {
                under_way(&held.list(&user)?.running, &about)
            };
            let whole = if known.is_some() {
                None
            } else {
                gathered::<S>(store, &user, &about)?
            };
            Ok((known, whole))
        })
        .await?;
    if let Some(known) = known {
        return Ok(known);
    }
    let whole = Work::Whole(whole.ok_or(Error::Failure(NOTHING_KEPT))?).under(id);
    begin(api, reader, whole)
}

fn under_way(tasks: &[Task], book: &str) -> Option<Task> {
    let ours = |task: &&Task| {
        let here = task.kind == TaskKind::Tidy && task.book.as_deref() == Some(book);
        here && whole_book(&task.title) && !task.status.ended()
    };
    tasks.iter().find(ours).cloned()
}

pub(super) fn begin<S: Services>(api: &Arc<Api<S>>, reader: &str, work: Work) -> std::result::Result<Task, Stop> {
    let tasks = Arc::clone(api.threads()?.tasks());
    let id = work.operation().to_owned();
    let handle = tasks.start(starting(reader, &id, work.book(), work.heading(), Status::Queued))?;
    let (api, user, running) = (Arc::clone(api), reader.to_owned(), Arc::clone(&tasks));
    tokio::spawn(async move {
        let written = written(&api, &handle, &user, work);
        if let Err(error) = running.run(&handle, written).await {
            tracing::info!(%error, "Writing in the notebook stopped");
        }
    });
    Ok(tasks.get(reader, &id)?.ok_or(Error::Failure("ai_task_not_found"))?)
}

async fn written<S: Services>(api: &Arc<Api<S>>, handle: &Arc<Handle<S>>, reader: &str, work: Work) -> Result<()> {
    let _alone = api.tidying.lock().await;
    handle.running(StepKind::CheckingNotes, "Reading your notes", None);
    let choice = chosen(api, reader, work.book()).await?;
    let choice = choice.ok_or(Error::Failure("ai_model_required"))?;
    let filing = Filing {
        work,
        choice: &choice,
        now: now(),
    };
    filed(api, handle, None, reader, filing).await
}
