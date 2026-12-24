use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _, TIDY};
use wordperch_intelligence_api::preferences::PreferencesCalls as _;
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::tasks::model::{Status, StepKind, Task, TaskKind};
use wordperch_intelligence_api::tasks::problems::{NOTES_CHANGED, NOTES_FULL, NOTES_MOVED_BACK, NOTES_UNUSABLE};
use wordperch_intelligence_api::tasks::store::{Handle as _, Start, Tasks as _};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_notebook_api::{Notebook as _, Packet, Place, Tidied};
use wordperch_providers_api::task::Written;
use wordperch_reading_api::position::{Position as _, Stopped};
use wordperch_store::{Error, Result, Store, now};

use super::account::Stop;
use super::ai::connected::standing_account;
use super::ai::space::{ai_on, settle};
use super::{Api, running};
use crate::hosts::{Choice, Handle};
use crate::{Ports, Services};

pub(super) const KIND: &str = wordperch_jobs_api::kinds::NOTEBOOK_TIDY.id;
const TITLE: &str = "Tidy notes";
const FORM: &str = "tidied_notes";
const POLL: Duration = Duration::from_mins(1);
const QUIET: i64 = 15 * 60;
const LATEST: i64 = 2 * 24 * 60 * 60;
const SHARE: Share<'static> = Share { kind: KIND, prefix: "" };
const PRIVATE: &str = "intelligence_book_private";
const CHANGED: &str = "intelligence_conflict";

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
    while let Some(run) = claimed(api, now).await? {
        let ended = match tidied(api, &run, now).await {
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

async fn claimed<S: Services>(api: &Arc<Api<S>>, now: i64) -> Result<Option<Run>> {
    if !api
        .db(|store| store.read(|db| Ok(S::Jobs::waiting(db, SHARE)?)))
        .await?
    {
        return Ok(None);
    }
    let token = wordperch_crypto::tokens::secret_token().map_err(|error| Error::Random(error.to_string()))?;
    let token = token[..32].to_owned();
    api.db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, SHARE, &token, now)?)))
        .await
}

fn keeps_notes<S: Services>(db: &Connection, reader: &str) -> Result<bool> {
    Ok(S::AiPreferences::read(db, reader)?.settings.keeps_notes())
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
    if !store.read(|db| Ok::<_, Error>(ai_on::<S>(db, reader, book)? && keeps_notes::<S>(db, reader)?))? {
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

struct Left<S: Services> {
    _api: std::marker::PhantomData<fn() -> S>,
    reader: String,
    book: String,
    title: String,
    place: Place,
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Left<S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async { Ok(self.title.clone()) })
    }

    fn evidence(&self, db: &Connection) -> Result<()> {
        if !ai_on::<S>(db, &self.reader, &self.book)? {
            return Err(Error::Failure(PRIVATE));
        }
        let here = S::AiSpaces::fence::<Ports<S>>(db, &self.reader, &self.book)?;
        let still = here
            .is_some_and(|here| here.edition == self.place.edition && (here.section, here.offset) >= self.place.spot());
        if still { Ok(()) } else { Err(Error::Failure(CHANGED)) }
    }
}

fn plain(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        Stop::Reply(_) => Error::Internal("tidying was answered with a reply"),
    }
}

fn shown(code: &'static str) -> Error {
    Error::Failure(match code {
        PRIVATE | NOTES_MOVED_BACK | NOTES_FULL => code,
        _ => NOTES_CHANGED,
    })
}

async fn tidied<S: Services>(api: &Arc<Api<S>>, run: &Run, now: i64) -> Result<()> {
    let Some((reader, book)) = run.subject.split_once('/') else {
        return Ok(());
    };
    let _alone = api.tidying.lock().await;
    let (user, about) = (reader.to_owned(), book.to_owned());
    let ended = async {
        let packet = api.db(move |store| prepared::<S>(store, &user, &about, now)).await?;
        let Some(packet) = packet else {
            return Ok(());
        };
        let threads = api.threads()?;
        let earlier = threads.tasks().get(reader, &packet.operation)?;
        if earlier.is_some_and(|task| task.sent.is_some() || !task.status.ended()) {
            return Ok(());
        }
        let Some(choice) = chosen(api, reader, &packet.book).await? else {
            return Ok(());
        };
        let start = starting(reader, &packet.operation, &packet.book, &packet.title, Status::Running);
        let handle = threads.tasks().start(start)?;
        let filing = Filing {
            packet,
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

fn starting(reader: &str, id: &str, book: &str, title: &str, status: Status) -> Start {
    let mut start = Start::new(
        Some(reader.to_owned()),
        id,
        TaskKind::Tidy,
        format!("{TITLE} on {title}"),
    );
    start.book = Some(book.to_owned());
    start.status = status;
    start
}

fn next_try(id: &str) -> String {
    let mut text = String::with_capacity(36);
    for (at, byte) in Sha256::digest(format!("again/{id}")).iter().take(16).enumerate() {
        if [4, 6, 8, 10].contains(&at) {
            text.push('-');
        }
        let _ = write!(text, "{byte:02x}");
    }
    text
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
    let title = failed.book_title.clone().unwrap_or_default();
    let mut start = starting(reader, &next, &book, &title, Status::Queued);
    start.title = failed.title;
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
    let packet = Packet { operation, ..packet };
    let choice = chosen(api, reader, &packet.book).await?;
    let choice = choice.ok_or(Error::Failure("ai_model_required"))?;
    let filing = Filing {
        packet,
        choice: &choice,
        now: at,
    };
    filed(api, handle, None, reader, filing).await
}

struct Filing<'a, S: Services> {
    packet: Packet,
    choice: &'a Choice<S>,
    now: i64,
}

async fn filed<S: Services>(
    api: &Arc<Api<S>>,
    handle: &Arc<Handle<S>>,
    run: Option<&Run>,
    reader: &str,
    filing: Filing<'_, S>,
) -> Result<()> {
    let Filing { packet, choice, now } = filing;
    let answer = asked(api, handle, reader, &packet, choice).await?;
    let judged = S::Notebook::judged(&packet, &answer).map_err(|code| {
        tracing::info!(code, "The model's notes could not be used");
        Error::Failure(NOTES_UNUSABLE)
    })?;
    let Some(tidying) = judged else {
        return Ok(());
    };
    if !tidying.dropped.is_empty() {
        let (count, codes) = (tidying.dropped.len(), tidying.dropped.join(" "));
        tracing::info!(count, codes, "Some of the model's notes were left out");
    }
    let (user, run) = (reader.to_owned(), run.cloned());
    let done = api
        .db(move |store| {
            store.write(|tx| {
                if let Some(run) = &run
                    && !S::Jobs::report(tx, run, 1, Some(1), None)?
                {
                    return Ok(Tidied::Refused(NOTES_CHANGED));
                }
                if !ai_on::<S>(tx, &user, &packet.book)? {
                    return Ok(Tidied::Refused(PRIVATE));
                }
                let tidied = S::Notebook::tidy::<Ports<S>>(tx, &user, &packet, &tidying, now * 1_000)?;
                if let Some(run) = &run {
                    S::Jobs::finish(tx, run, "done", None, now)?;
                }
                Ok(tidied)
            })
        })
        .await?;
    match done {
        Tidied::Applied(applied) => {
            let pages = applied.change.pages.iter().map(|at| (at.page.clone(), at.revision));
            api.pages_changed(reader, Some(&applied.change.id), pages.collect());
            Ok(())
        }
        Tidied::Refused(code) => Err(shown(code)),
    }
}

async fn chosen<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> Result<Option<Choice<S>>> {
    let routes = running::routes_for(api, reader).await.map_err(plain)?;
    let Some(account) = standing_account(api, reader, &routes).await.map_err(plain)? else {
        return Ok(None);
    };
    let (user, book) = (reader.to_owned(), book.to_owned());
    api.db(move |store| store.read(|db| S::AiModels::resolve(db, &user, Some(&book), TIDY, Some(&account), &routes)))
        .await
}

async fn asked<S: Services>(
    api: &Arc<Api<S>>,
    handle: &Arc<Handle<S>>,
    reader: &str,
    packet: &Packet,
    choice: &Choice<S>,
) -> Result<serde_json::Value> {
    let left = Left::<S> {
        _api: std::marker::PhantomData,
        reader: reader.to_owned(),
        book: packet.book.clone(),
        title: packet.title.clone(),
        place: packet.place.clone(),
    };
    let tasks = Arc::clone(api.threads()?.tasks());
    let runner = crate::hosts::Runner::<'_, S> {
        gated: crate::hosts::Gated::<'_, S> {
            tasks: &tasks,
            current: Some(handle),
            link: None,
            library: &left,
            runs: running::RUNS,
        },
        reader,
        book: Some(&packet.book),
    };
    let asking = S::Notebook::asking(packet);
    let form = Form {
        task: TIDY,
        title: format!("{TITLE} on {}", packet.title),
        written: Written {
            name: FORM,
            instructions: asking.instructions,
            prompt: asking.prompt,
            schema: asking.schema,
            budget: asking.budget,
        },
        passages: asking.passages,
        operation: packet.operation.clone(),
    };
    Ok(S::AiModels::run_form::<Ports<S>>(&runner, choice, form).await?.answer)
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
