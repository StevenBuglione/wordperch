use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _, TIDY};
use wordperch_intelligence_api::gate::Route;
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::tasks::model::{Status, TaskKind};
use wordperch_intelligence_api::tasks::problems::{NOTES_CHANGED, NOTES_FULL, NOTES_MOVED_BACK, NOTES_UNUSABLE};
use wordperch_intelligence_api::tasks::store::Start;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_jobs_api::{Queue as _, Run};
use wordperch_notebook_api::{Asking, Goal, Notebook as _, Packet, Place, Reworked, Tidied, Tidying, Trying, Whole};
use wordperch_providers_api::task::Written;
use wordperch_store::{Error, Result};

use super::super::account::Stop;
use super::super::ai::connected::standing_account;
use super::super::ai::space::ai_on;
use super::super::{Api, running};
use super::{keeps_notes, turns};
use crate::hosts::{Choice, Handle};
use crate::{Ports, Services};

pub(super) const PRIVATE: &str = "intelligence_book_private";
const CHANGED: &str = "intelligence_conflict";
pub(super) const ON_ONE_PAGE: &str = "One page for";
const A_RULE: &str = "Trying a rule on";
const A_LAYOUT: &str = "Trying a layout on";

pub(super) enum Work {
    Tidy(Box<Packet>),
    Whole(Whole),
    Trial(Trying),
}

enum Judged {
    Notes(Box<Tidying>),
    Lines(Vec<Reworked>),
}

pub(super) fn whole_book(heading: &str) -> bool {
    heading.starts_with(ON_ONE_PAGE)
}

pub(super) fn a_trial(heading: &str) -> bool {
    heading.starts_with(A_RULE) || heading.starts_with(A_LAYOUT)
}

impl Work {
    pub(super) fn book(&self) -> &str {
        match self {
            Self::Tidy(packet) => &packet.book,
            Self::Whole(whole) => &whole.book,
            Self::Trial(trying) => &trying.book,
        }
    }

    pub(super) fn operation(&self) -> &str {
        match self {
            Self::Tidy(packet) => &packet.operation,
            Self::Whole(whole) => &whole.operation,
            Self::Trial(trying) => &trying.operation,
        }
    }

    pub(super) fn under(mut self, id: String) -> Self {
        match &mut self {
            Self::Tidy(packet) => packet.operation = id,
            Self::Whole(whole) => whole.operation = id,
            Self::Trial(trying) => trying.operation = id,
        }
        self
    }

    pub(super) fn heading(&self) -> String {
        match self {
            Self::Tidy(packet) => format!("{} on {}", super::TITLE, packet.title),
            Self::Whole(whole) => format!("{ON_ONE_PAGE} {}", whole.title),
            Self::Trial(trying) => {
                let what = match trying.goal {
                    Goal::Rule(_) => A_RULE,
                    Goal::Layout(_) => A_LAYOUT,
                };
                format!("{what} {}", trying.page.title)
            }
        }
    }

    fn title(&self) -> &str {
        match self {
            Self::Tidy(packet) => &packet.title,
            Self::Whole(whole) => &whole.title,
            Self::Trial(trying) => &trying.title,
        }
    }

    const fn place(&self) -> &Place {
        match self {
            Self::Tidy(packet) => &packet.place,
            Self::Whole(whole) => &whole.place,
            Self::Trial(trying) => &trying.place,
        }
    }

    fn tried(&self) -> Option<(String, i64)> {
        match self {
            Self::Trial(trying) => Some((trying.page.id.clone(), trying.page.revision)),
            Self::Tidy(_) | Self::Whole(_) => None,
        }
    }

    const fn form(&self) -> &'static str {
        match self {
            Self::Tidy(_) => "tidied_notes",
            Self::Whole(_) => "whole_book",
            Self::Trial(_) => "one_page_tried",
        }
    }

    fn asking<S: Services>(&self) -> Asking {
        match self {
            Self::Tidy(packet) => S::Notebook::asking(packet),
            Self::Whole(whole) => S::Notebook::asking_whole(whole),
            Self::Trial(trying) => S::Notebook::asking_trial(trying),
        }
    }

    fn judged<S: Services>(&self, answer: &Value) -> std::result::Result<Option<Judged>, &'static str> {
        let notes = match self {
            Self::Tidy(packet) => S::Notebook::judged(packet, answer)?,
            Self::Whole(whole) => S::Notebook::judged_whole(whole, answer)?,
            Self::Trial(trying) => {
                return S::Notebook::judged_trial(trying, answer).map(|lines| Some(Judged::Lines(lines)));
            }
        };
        Ok(notes.map(Box::new).map(Judged::Notes))
    }

    fn save<S: Services>(&self, db: &Connection, reader: &str, written: &Judged, now: i64) -> Result<Tidied> {
        match (self, written) {
            (Self::Tidy(packet), Judged::Notes(notes)) => S::Notebook::tidy::<Ports<S>>(db, reader, packet, notes, now),
            (Self::Whole(whole), Judged::Notes(notes)) => {
                S::Notebook::save_whole::<Ports<S>>(db, reader, whole, notes, now)
            }
            (Self::Trial(trying), Judged::Lines(lines)) => {
                S::Notebook::save_trial::<Ports<S>>(db, reader, trying, lines, None, now)
            }
            _ => Err(Error::Internal("an answer was judged as something else")),
        }
    }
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

    fn evidence(&self, db: &Connection, _route: &Route) -> Result<()> {
        if !ai_on::<S>(db, &self.reader, &self.book)? {
            return Err(Error::Failure(PRIVATE));
        }
        let here = S::AiSpaces::fence::<Ports<S>>(db, &self.reader, &self.book)?;
        let still = here
            .is_some_and(|here| here.edition == self.place.edition && (here.section, here.offset) >= self.place.spot());
        if still { Ok(()) } else { Err(Error::Failure(CHANGED)) }
    }
}

pub(super) fn plain(stop: Stop) -> Error {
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

pub(super) fn starting(reader: &str, id: &str, book: &str, title: String, status: Status) -> Start {
    let mut start = Start::new(Some(reader.to_owned()), id, TaskKind::Tidy, title);
    start.book = Some(book.to_owned());
    start.status = status;
    start
}

pub(super) fn next_try(id: &str) -> String {
    let mut text = String::with_capacity(36);
    for (at, byte) in Sha256::digest(format!("again/{id}")).iter().take(16).enumerate() {
        if [4, 6, 8, 10].contains(&at) {
            text.push('-');
        }
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(super) struct Filing<'a, S: Services> {
    pub(super) work: Work,
    pub(super) choice: &'a Choice<S>,
    pub(super) now: i64,
}

pub(super) async fn filed<S: Services>(
    api: &Arc<Api<S>>,
    handle: &Arc<Handle<S>>,
    run: Option<&Run>,
    reader: &str,
    filing: Filing<'_, S>,
) -> Result<()> {
    let Filing { work, choice, now } = filing;
    let asking = Box::pin(asked(api, handle, reader, &work, choice));
    let answer = turns::unless_asked(api, reader, asking).await?;
    let judged = work.judged::<S>(&answer).map_err(|code| {
        tracing::info!(code, "The model's notes could not be used");
        Error::Failure(NOTES_UNUSABLE)
    })?;
    let Some(written) = judged else {
        return Ok(());
    };
    if let Judged::Notes(tidying) = &written
        && !tidying.dropped.is_empty()
    {
        let (count, codes) = (tidying.dropped.len(), tidying.dropped.join(" "));
        tracing::info!(count, codes, "Some of the model's notes were left out");
    }
    let (user, run) = (reader.to_owned(), run.cloned());
    let tried = work.tried();
    let done = api
        .db(move |store| {
            store.write(|tx| {
                if let Some(run) = &run
                    && !S::Jobs::report(tx, run, 1, Some(1), None)?
                {
                    return Ok(Tidied::Refused(NOTES_CHANGED));
                }
                if !ai_on::<S>(tx, &user, work.book())? {
                    return Ok(Tidied::Refused(PRIVATE));
                }
                if run.is_some() && !keeps_notes::<S>(tx, &user)? {
                    return Ok(Tidied::Refused(NOTES_CHANGED));
                }
                let tidied = work.save::<S>(tx, &user, &written, now * 1_000)?;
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
        Tidied::Shown => {
            api.pages_changed(reader, None, tried.into_iter().collect());
            Ok(())
        }
        Tidied::Refused(code) => Err(shown(code)),
    }
}

pub(super) async fn chosen<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> Result<Option<Choice<S>>> {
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
    work: &Work,
    choice: &Choice<S>,
) -> Result<Value> {
    let left = Left::<S> {
        _api: std::marker::PhantomData,
        reader: reader.to_owned(),
        book: work.book().to_owned(),
        title: work.title().to_owned(),
        place: work.place().clone(),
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
        book: Some(work.book()),
    };
    let asking = work.asking::<S>();
    let form = Form {
        task: TIDY,
        title: work.heading(),
        written: Written {
            name: work.form(),
            instructions: asking.instructions,
            prompt: asking.prompt,
            schema: asking.schema,
            extras: asking.extras,
            budget: asking.budget,
        },
        passages: asking.passages,
        operation: work.operation().to_owned(),
    };
    Ok(S::AiModels::run_form::<Ports<S>>(&runner, choice, form).await?.answer)
}
