use std::collections::VecDeque;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use wordperch_library_api::people::{People as _, Person, PortraitFiles as _};
use wordperch_plugins_api::host::Host as _;
use wordperch_sources_api::records::KnownWork;
use wordperch_sources_api::source::{Answer, Introduction, Source};
use wordperch_sources_api::{Ask, Fetched, Installed, Portrait, Sources as _, Subject, Writer};
use wordperch_store::{Error, Result, now};

use super::super::Api;
use super::agreeing;
use super::filling::draw;
use super::opened::within;
use super::said::{self, credit, known_works, say};
use crate::Services;

const NOTHING_TO_ASK: Duration = Duration::from_mins(10);
const BETWEEN_WRITERS: Duration = Duration::from_millis(100);
const LIST_LASTS: Duration = Duration::from_mins(5);
const MOST_QUESTIONS: usize = 12;

pub(in crate::api) type Asked = Arc<dyn Source>;

#[derive(Debug, Default)]
pub(super) struct Queue {
    writers: VecDeque<Writer>,
    filled: Option<Instant>,
    asked: u32,
}

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    let mut seen = None;
    loop {
        let first = seen.is_none();
        let change = api.upgrade()?.plugin_host().await?.next_change(seen);
        seen = Some(change.await?);
        let change = api.upgrade()?.plugin_host().await?.next_change(seen);
        tokio::select! {
            stopped = work(&api, first) => stopped?,
            next = change => { next?; }
            () = agreed(&api) => {}
        }
    }
}

async fn agreed<S: Services>(api: &Weak<Api<S>>) {
    let Some(agreed) = api.upgrade().map(|api| Arc::clone(&api.people.agreed)) else {
        return;
    };
    agreed.notified().await;
}

async fn work<S: Services>(api: &Weak<Api<S>>, first: bool) -> Option<()> {
    {
        let api = api.upgrade()?;
        if let Err(error) = agreeing::arrange_now(&api, first).await {
            tracing::warn!(%error, "What outside sources said about writers could not be put in order");
        }
    }
    let news = api.upgrade()?.people.opened.news();
    let mut queue = Queue::default();
    loop {
        let wait = {
            let api = api.upgrade()?;
            let mut sources = api.plugin_host().await?.sources();
            sources.retain(|_| api.config.upkeep.outside_sources);
            step(&api, sources, &mut queue).await.unwrap_or_else(|error| {
                tracing::warn!(%error, "What outside sources say about writers could not be kept");
                NOTHING_TO_ASK
            })
        };
        if within(&news, wait).await {
            queue = Queue::default();
        }
    }
}

pub(super) async fn arrange<S: Services>(api: &Arc<Api<S>>, installed: Vec<Installed>, first: bool) -> Result<()> {
    let changed = api
        .db(move |store| store.write(|tx| Ok(S::Sources::installed(tx, &installed)?)))
        .await?;
    if first {
        said::fetch_missing(api).await?;
    }
    if changed || first {
        api.adding.sources_changed();
        said::again(api).await?;
    }
    Ok(())
}

pub(in crate::api) async fn ordered<S: Services>(
    api: &Arc<Api<S>>,
    subject: Subject,
    sources: Vec<Asked>,
) -> Result<Vec<Asked>> {
    let about = |source: &Introduction| match subject {
        Subject::People => source.people.is_some(),
        Subject::Books => source.books.is_some(),
    };
    let mut sources: Vec<Asked> = sources.into_iter().filter(|one| about(one.introduction())).collect();
    let ids: Vec<String> = sources.iter().map(|one| one.introduction().id.clone()).collect();
    let order = api
        .db(move |store| store.read(|db| Ok(S::Sources::ordered(db, subject, &ids)?)))
        .await?;
    sources.sort_by_key(|one| order.iter().position(|id| *id == one.introduction().id));
    Ok(sources)
}

pub(in crate::api) async fn allowed<S: Services>(api: &Arc<Api<S>>, mut sources: Vec<Asked>) -> Result<Vec<Asked>> {
    let asking = sources.clone();
    let allowed = api
        .db(move |store| store.read(|db| Ok(S::Sources::allowed(db, &introductions(&asking))?)))
        .await?;
    sources.retain(|one| allowed.contains(&one.introduction().id));
    Ok(sources)
}

fn introductions(sources: &[Asked]) -> Vec<&Introduction> {
    sources.iter().map(|source| source.introduction()).collect()
}

pub(super) fn writers<S: Services>(db: &Connection) -> rusqlite::Result<Vec<Writer>> {
    let writers = S::LibraryPeople::writers(db, now())?.into_iter();
    Ok(writers
        .map(|one| Writer {
            connection: one.connection,
            id: one.id,
            name: one.name,
            pictured: one.pictured,
        })
        .collect())
}

fn due<S: Services>(
    db: &Connection,
    draws: bool,
    asking: &[Asked],
    opened: &[(String, String)],
) -> rusqlite::Result<VecDeque<Writer>> {
    let mut writers = writers::<S>(db)?;
    for writer in &mut writers {
        writer.pictured |= !draws;
    }
    writers.sort_by_key(|writer| {
        let place = opened
            .iter()
            .position(|(connection, id)| *connection == writer.connection && *id == writer.id);
        place.unwrap_or(usize::MAX)
    });
    let due = S::Sources::due(db, &writers, &introductions(asking), now())?;
    Ok(due.into_iter().cloned().collect())
}

pub(super) async fn step<S: Services>(api: &Arc<Api<S>>, sources: Vec<Asked>, queue: &mut Queue) -> Result<Duration> {
    let sources = allowed(api, ordered(api, Subject::People, sources).await?).await?;
    if sources.is_empty() {
        return Ok(NOTHING_TO_ASK);
    }
    if queue.writers.is_empty() || queue.filled.is_none_or(|at| at.elapsed() > LIST_LASTS) {
        let idle = queue.filled.is_some() && queue.asked == 0;
        *queue = Queue::default();
        if idle {
            return Ok(NOTHING_TO_ASK);
        }
        let (draws, asking) = (api.prepare.helper.is_some(), sources.clone());
        let (opened, languages) = (api.people.opened.newest_first(), api.people.opened.languages());
        queue.writers = api
            .db(move |store| {
                if !languages.is_empty() {
                    store.write(|tx| Ok::<_, Error>(S::Sources::read_in(tx, &languages, now())?))?;
                }
                store.read(|db| Ok(due::<S>(db, draws, &asking, &opened)?))
            })
            .await?;
        queue.filled = Some(Instant::now());
    }
    let Some(writer) = queue.writers.pop_front() else {
        *queue = Queue::default();
        return Ok(NOTHING_TO_ASK);
    };
    queue.asked += look(api, &sources, Arc::new(writer)).await?;
    Ok(BETWEEN_WRITERS)
}

async fn look<S: Services>(api: &Arc<Api<S>>, sources: &[Asked], writer: Arc<Writer>) -> Result<u32> {
    let mut requests = 0;
    let who = Arc::clone(&writer);
    let works: Arc<[KnownWork]> = api
        .db(move |store| store.read(|db| Ok(known_works::<S>(db, who.who())?)))
        .await?
        .into();
    for _ in 0..MOST_QUESTIONS {
        let (who, known, asking) = (Arc::clone(&writer), Arc::clone(&works), sources.to_vec());
        let ask: Option<Ask> = api
            .db(move |store| store.write(|tx| Ok(S::Sources::next(tx, &who, &known, &introductions(&asking), now())?)))
            .await?;
        let Some(ask) = ask else { break };
        let source = named(sources, &ask.source)?;
        let answered = source.people(&ask.question, ask.allowance).await;
        requests += answered.requests;
        if let Answer::Failed(why) = &answered.answer {
            tracing::info!(source = ask.source, why, "A source could not say who a writer is");
        }
        let (who, known) = (Arc::clone(&writer), Arc::clone(&works));
        api.db(move |store| {
            store.write(|tx| {
                S::Sources::spent(tx, &ask.source, answered.requests, now())?;
                Ok(S::Sources::answered(tx, &who, &known, &ask, answered.answer, now())?)
            })
        })
        .await?;
    }
    let who = Arc::clone(&writer);
    api.db(move |store| store.write(|tx| Ok(say::<S>(tx, who.who())?)))
        .await?;
    if !writer.pictured {
        requests += portrait(api, sources, &writer).await?;
    }
    Ok(requests)
}

fn named<'a>(sources: &'a [Asked], id: &str) -> Result<&'a Asked> {
    let source = sources.iter().find(|source| source.introduction().id == id);
    source.ok_or(Error::Internal("a source that was asked is not there"))
}

async fn portrait<S: Services>(api: &Arc<Api<S>>, sources: &[Asked], writer: &Arc<Writer>) -> Result<u32> {
    let mut requests = 0;
    for _ in sources {
        let (who, asking) = (Arc::clone(writer), sources.to_vec());
        let wanted: Option<Portrait> = api
            .db(move |store| store.read(|db| Ok(S::Sources::portrait(db, who.who(), &introductions(&asking), now())?)))
            .await?;
        let Some(wanted) = wanted else { break };
        let source = named(sources, &wanted.source)?;
        let answered = source.picture(&wanted.picture.address, wanted.allowance).await;
        requests += answered.requests;
        let (fetched, bytes) = match answered.answer {
            Answer::Found(bytes) => (Fetched::Kept, bytes),
            Answer::Nothing => (Fetched::Unusable, Vec::new()),
            Answer::Busy { wait_seconds } => (Fetched::Busy(wait_seconds), Vec::new()),
            Answer::Failed(_) => (Fetched::Failed, Vec::new()),
        };
        keep(api, writer, wanted, answered.requests, (fetched, bytes)).await?;
        if matches!(fetched, Fetched::Busy(_) | Fetched::Failed) {
            break;
        }
    }
    Ok(requests)
}

async fn keep<S: Services>(
    api: &Arc<Api<S>>,
    writer: &Arc<Writer>,
    wanted: Portrait,
    requests: u32,
    (mut fetched, bytes): (Fetched, Vec<u8>),
) -> Result<()> {
    let _one_at_a_time = api.people.filling.lock().await;
    let mut picture = None;
    if let (Fetched::Kept, Some(helper)) = (fetched, api.prepare.helper.clone()) {
        let files = S::LibraryPortraits::new(&api.config.assets);
        let work = move || {
            let drawn = draw(&helper, &bytes).map_err(std::io::Error::other)?;
            if let Some(picture) = &drawn {
                files.keep(picture)?;
            }
            Ok::<_, std::io::Error>(drawn)
        };
        match tokio::task::spawn_blocking(work).await {
            Ok(Ok(drawn)) => picture = drawn,
            Ok(Err(error)) => {
                tracing::warn!(%error, "A source's portrait could not be drawn");
                fetched = Fetched::Failed;
            }
            Err(_) => return Err(Error::Internal("a portrait's drawing stopped")),
        }
    }
    if picture.is_none() && fetched == Fetched::Kept {
        fetched = Fetched::Unusable;
    }
    let who = Arc::clone(writer);
    api.db(move |store| {
        store.write(|tx| {
            let who = who.who();
            S::Sources::spent(tx, &wanted.source, requests, now())?;
            S::Sources::portrait_fetched(tx, who, &wanted.source, fetched, now())?;
            if let Some(picture) = &picture {
                let person = Person {
                    connection: who.connection,
                    id: who.id,
                };
                let credit = credit(wanted.name, wanted.picture.credit);
                S::LibraryPeople::keep_source_portrait(tx, person, &wanted.source, &credit, picture, now())?;
                say::<S>(tx, who)?;
            }
            Ok(())
        })
    })
    .await
}
