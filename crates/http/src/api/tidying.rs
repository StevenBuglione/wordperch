use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use wordperch_contract::types::NotePageChange;
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _, TIDY};
use wordperch_intelligence_api::providers::task::Written;
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_notebook_api::{Notebook as _, Packet, Place, Tidied};
use wordperch_reading_api::position::{Position as _, Stopped};
use wordperch_store::{Error, Result, Store, now};

use super::account::Stop;
use super::ai::connected::standing_account;
use super::ai::space::{ai_on, settle};
use super::{Api, running};
use crate::{Ports, Services};

pub(super) const KIND: &str = wordperch_jobs_api::kinds::NOTEBOOK_TIDY.id;
const TITLE: &str = "Tidy notes";
const FORM: &str = "tidied_notes";
const POLL: Duration = Duration::from_mins(1);
const LONGEST: Duration = Duration::from_mins(5);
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

fn unexpected(stop: Stop) -> Result<()> {
    match stop {
        Stop::Fail(Error::Failure(code)) | Stop::Library(code) => {
            tracing::info!(code, "Notes wait for the next time the reader stops");
            Ok(())
        }
        Stop::Fail(error) => Err(error),
        Stop::Reply(_) => Err(Error::Internal("tidying was answered with a reply")),
    }
}

async fn tidied<S: Services>(api: &Arc<Api<S>>, run: &Run, now: i64) -> Result<()> {
    let Some((reader, book)) = run.subject.split_once('/') else {
        return Ok(());
    };
    let (user, about) = (reader.to_owned(), book.to_owned());
    let packet = api.db(move |store| prepared::<S>(store, &user, &about, now)).await;
    let packet = match packet {
        Ok(Some(packet)) => packet,
        Ok(None) => return Ok(()),
        Err(error) => return unexpected(Stop::Fail(error)),
    };
    match tidy(api, run, reader, packet, now).await {
        Ok(None) => Ok(()),
        Ok(Some(change)) => {
            let pages = change.pages.iter().map(|at| (at.page.clone(), at.revision));
            api.pages_changed(reader, &change.id, pages.collect());
            Ok(())
        }
        Err(stop) => unexpected(stop),
    }
}

async fn tidy<S: Services>(
    api: &Arc<Api<S>>,
    run: &Run,
    reader: &str,
    packet: Packet,
    now: i64,
) -> std::result::Result<Option<NotePageChange>, Stop> {
    let Some(answer) = asked(api, reader, &packet).await? else {
        return Ok(None);
    };
    let judged = S::Notebook::judged(&packet, &answer).map_err(|code| Stop::Fail(Error::Failure(code)))?;
    let Some(tidying) = judged else {
        return Ok(None);
    };
    let (user, run) = (reader.to_owned(), run.clone());
    let done = api
        .db(move |store| {
            store.write(|tx| {
                let wanted = S::Jobs::report(tx, &run, 1, Some(1), None)?;
                if !wanted || !ai_on::<S>(tx, &user, &packet.book)? {
                    return Ok(Tidied::Refused("stopped"));
                }
                let tidied = S::Notebook::tidy::<Ports<S>>(tx, &user, &packet, &tidying, now * 1_000)?;
                S::Jobs::finish(tx, &run, "done", None, now)?;
                Ok(tidied)
            })
        })
        .await?;
    match done {
        Tidied::Applied(applied) => Ok(Some(applied.change)),
        Tidied::Refused(code) => Err(Stop::Fail(Error::Failure(code))),
    }
}

async fn asked<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    packet: &Packet,
) -> std::result::Result<Option<serde_json::Value>, Stop> {
    let routes = running::routes_for(api, reader).await?;
    let Some(account) = standing_account(api, reader, &routes).await? else {
        return Ok(None);
    };
    let (user, book) = (reader.to_owned(), packet.book.clone());
    let choice = api
        .db(move |store| store.read(|db| S::AiModels::resolve(db, &user, Some(&book), TIDY, Some(&account), &routes)))
        .await?;
    let Some(choice) = choice else {
        return Ok(None);
    };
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
            current: None,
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
    let filled = tokio::time::timeout(LONGEST, S::AiModels::run_form::<Ports<S>>(&runner, &choice, form))
        .await
        .unwrap_or(Err(Error::Failure("tidy_took_too_long")))?;
    Ok(Some(filled.answer))
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
