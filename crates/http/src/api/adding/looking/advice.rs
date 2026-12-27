mod asking;
mod matching;
mod naming;

use std::sync::{Arc, Weak};
use std::time::Duration;

use rusqlite::Connection;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{Adding as _, Listed};
use wordperch_intelligence_api::tasks::model::{Origin, TaskKind};
use wordperch_intelligence_api::tasks::store::{Start, Tasks as _};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::usage::UsageCalls as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_store::{Result, now};

use super::super::super::Api;
use super::super::super::ai::space::ai_on;
use super::{Source, may_leave, sources};
use crate::{Ports, Services};
use asking::{Request, chosen, filled};
use matching::Matching;
use naming::Naming;

const FIRST: Duration = Duration::from_secs(15);
const LOOK_AGAIN: Duration = Duration::from_mins(10);
const RECENT: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Default)]
pub(in crate::api::adding) struct Advice(tokio::sync::Notify);

impl Advice {
    pub(in crate::api::adding) fn nudge(&self) {
        self.0.notify_one();
    }
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    tokio::time::sleep(FIRST).await;
    loop {
        if let Err(error) = round(&api.upgrade()?, now()).await {
            tracing::warn!(%error, "The reader's AI could not be asked about added books");
        }
        let api = api.upgrade()?;
        let news = api.adding.looking.advice.0.notified();
        let _ = tokio::time::timeout(LOOK_AGAIN, news).await;
    }
}

pub(in crate::api::adding) async fn round<S: Services>(api: &Arc<Api<S>>, now: i64) -> Result<()> {
    let sources = sources(api).await?;
    if sources.is_empty() {
        return Ok(());
    }
    let books = api
        .db(move |store| store.read(|db| S::Adding::listed_since(db, now - RECENT)))
        .await?;
    for listed in books {
        if let Err(error) = Box::pin(advised(api, &sources, listed, now)).await {
            tracing::info!(%error, "The reader's AI was no help with an added book");
        }
    }
    Ok(())
}

enum Goal {
    Name(Naming),
    Match(Matching),
}

struct Wanted {
    reader: String,
    book: String,
    goal: Goal,
}

impl Wanted {
    fn request(&self) -> Request {
        match &self.goal {
            Goal::Name(naming) => naming.request(),
            Goal::Match(matching) => matching.request(),
        }
    }

    fn called(&self) -> &str {
        match &self.goal {
            Goal::Name(naming) => naming.called(),
            Goal::Match(matching) => matching.called(),
        }
    }
}

fn wanted<S: Services>(db: &Connection, listed: &Listed, sources: &[Source], now: i64) -> Result<Option<Wanted>> {
    let entry = listed.entry.as_str();
    let (Some(reader), Some((_, book))) = (listed.reader.clone(), S::LibraryCopies::listed(db, NATIVE, entry)?) else {
        return Ok(None);
    };
    let goal = match naming::wanted::<S>(db, entry, sources)? {
        Some(naming) => Some(Goal::Name(naming)),
        None => matching::wanted::<S>(db, listed, now)?.map(Goal::Match),
    };
    let Some(goal) = goal else { return Ok(None) };
    let open = may_leave::<S>(db, entry)?
        && ai_on::<S>(db, &reader, &book)?
        && S::AiUsage::may_place::<Ports<S>>(db, &reader, now)?;
    Ok(open.then_some(Wanted { reader, book, goal }))
}

async fn advised<S: Services>(api: &Arc<Api<S>>, sources: &[Source], listed: Listed, now: i64) -> Result<()> {
    let (about, asking) = (listed.clone(), sources.to_vec());
    let wanted = api
        .db(move |store| store.read(|db| wanted::<S>(db, &about, &asking, now)))
        .await?;
    let Some(wanted) = wanted else { return Ok(()) };
    let request = wanted.request();
    let operation = request.operation(&listed.entry);
    let tasks = Arc::clone(api.threads()?.tasks());
    if tasks.get(&wanted.reader, &operation)?.is_some() {
        return Ok(());
    }
    let Some(choice) = chosen(api, &wanted.reader, &wanted.book).await? else {
        return Ok(());
    };
    let mut start = Start::new(
        Some(wanted.reader.clone()),
        operation.clone(),
        TaskKind::Other,
        request.title.clone(),
    );
    start.book = Some(wanted.book.clone());
    start.origin = Origin::Background;
    let handle = tasks.start(start)?;
    let work = async {
        let about = asking::About {
            reader: &wanted.reader,
            book: &wanted.book,
            called: wanted.called(),
            entry: &listed.entry,
            operation: &operation,
        };
        let answer = Box::pin(filled(api, &handle, &choice, about, request)).await?;
        match wanted.goal {
            Goal::Name(naming) => naming.taken(api, sources, listed.clone(), &answer).await,
            Goal::Match(matching) => matching.taken(api, listed.clone(), &answer).await,
        }
    };
    tasks.run(&handle, work).await
}
