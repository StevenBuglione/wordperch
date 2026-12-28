pub(super) mod advice;
mod asked;
mod fields;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_folders_api::NATIVE;
use wordperch_folders_api::adding::{Adding as _, Listed, Sought};
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::first_published::{FirstPublished as _, Learned};
use wordperch_library_api::fitting::{Lifted, Placing as _};
use wordperch_plugins_api::host::Host as _;
use wordperch_sources_api::books::{Book, BookFinding, Books as _, Heard, Known, Said};
use wordperch_sources_api::records::Identifier;
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_sources_api::{Ask, Sources as _, Subject};
use wordperch_store::{Error, Result, now};

use super::super::people::looking::{Asked as Source, allowed, ordered};
use super::super::{Api, catalog};
use super::fitting;
use super::placed::Asked;
use crate::Services;

pub(super) use asked::{again, answered, leave, search};

const FIRST: Duration = Duration::from_secs(5);
const NOTHING_TO_ASK: Duration = Duration::from_mins(10);
const BETWEEN_BOOKS: Duration = Duration::from_millis(100);
const AT_ONCE: usize = 20;
const MOST_QUESTIONS: usize = 12;

#[derive(Debug, Default)]
pub(super) struct Looking {
    on: AtomicBool,
    changed: AtomicBool,
    news: tokio::sync::Notify,
    pub(super) advice: advice::Advice,
    #[cfg(test)]
    pub(super) made_up: std::sync::Mutex<Vec<Source>>,
}

impl Looking {
    pub(super) fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub(super) fn nudge(&self) {
        self.news.notify_one();
    }

    pub(super) fn sources_changed(&self) {
        self.changed.store(true, Ordering::Relaxed);
        self.nudge();
    }
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
    advice::start(api);
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    tokio::time::sleep(FIRST).await;
    loop {
        let wait = round(&api.upgrade()?).await;
        let wait = wait.unwrap_or_else(|error| {
            tracing::warn!(%error, "Added books could not be looked up");
            NOTHING_TO_ASK
        });
        if !wait.is_zero() {
            let api = api.upgrade()?;
            let news = api.adding.looking.news.notified();
            let _ = tokio::time::timeout(wait, news).await;
        }
    }
}

async fn installed<S: Services>(api: &Arc<Api<S>>) -> Vec<Source> {
    #[cfg(test)]
    {
        let made_up = api.adding.looking.made_up.lock().unwrap().clone();
        if !made_up.is_empty() {
            return made_up;
        }
    }
    match api.plugin_host().await {
        Some(host) if api.config.upkeep.outside_sources => host.sources(),
        Some(_) | None => Vec::new(),
    }
}

async fn sources<S: Services>(api: &Arc<Api<S>>) -> Result<Vec<Source>> {
    allowed(api, ordered(api, Subject::Books, installed(api).await).await?).await
}

fn introductions(sources: &[Source]) -> Vec<&Introduction> {
    sources.iter().map(|source| source.introduction()).collect()
}

const fn named(entry: &str) -> Book<'_> {
    Book {
        connection: NATIVE,
        id: entry,
    }
}

pub(super) async fn round<S: Services>(api: &Arc<Api<S>>) -> Result<Duration> {
    let looking = &api.adding.looking;
    let changed = looking.changed.swap(false, Ordering::Relaxed);
    let sources = sources(api).await?;
    looking.on.store(!sources.is_empty(), Ordering::Relaxed);
    let asking = sources.clone();
    let (mut waiting, known) = api
        .db(move |store| {
            store.write(|tx| {
                let books = keep_listed::<S>(tx)?;
                let ids: Vec<String> = books.iter().map(|book| book.entry.clone()).collect();
                let mut wanted = S::SourceBooks::waiting(tx, NATIVE, &ids, &introductions(&asking), now())?;
                keep_open::<S>(tx, &mut wanted)?;
                let known = if changed {
                    S::SourceBooks::answered_books(tx, NATIVE)?
                } else {
                    Vec::new()
                };
                let pick = |wanted: &[String]| -> Vec<Listed> {
                    let wanted = |book: &&Listed| wanted.contains(&book.entry);
                    books.iter().filter(wanted).cloned().collect()
                };
                Ok::<_, Error>((pick(&wanted), pick(&known)))
            })
        })
        .await?;
    for book in known {
        tell(api, &sources, book).await?;
    }
    let more = waiting.len() > AT_ONCE;
    waiting.truncate(AT_ONCE);
    for book in waiting {
        look(api, &sources, book).await?;
        tokio::time::sleep(BETWEEN_BOOKS).await;
    }
    Ok(if more { Duration::ZERO } else { NOTHING_TO_ASK })
}

pub(super) fn keep_listed<S: Services>(db: &Connection) -> Result<Vec<Listed>> {
    let books = S::Adding::listed(db)?;
    let ids: Vec<String> = books.iter().map(|book| book.entry.clone()).collect();
    S::SourceBooks::keep_only(db, NATIVE, &ids)?;
    Ok(books)
}

fn said(sought: Sought) -> Said {
    let Sought {
        metadata,
        named_after_file,
    } = sought;
    Said {
        title: metadata.title,
        named_after_file,
        authors: metadata.authors,
        identifiers: metadata
            .identifiers
            .into_iter()
            .map(|one| Identifier {
                kind: one.kind,
                value: one.value,
            })
            .collect(),
        language: metadata.language,
        published: metadata.date,
        series: metadata.series,
        number: metadata.number,
    }
}

fn may_leave<S: Services>(db: &Connection, entry: &str) -> Result<bool> {
    Ok(S::LibraryCopies::open_to_sources(db, NATIVE, entry)?)
}

fn keep_open<S: Services>(db: &Connection, entries: &mut Vec<String>) -> Result<()> {
    for entry in std::mem::take(entries) {
        if may_leave::<S>(db, &entry)? {
            entries.push(entry);
        }
    }
    Ok(())
}

fn ask_next<S: Services>(db: &Connection, entry: &str, sources: &[&Introduction]) -> Result<Option<(Said, Ask)>> {
    if !may_leave::<S>(db, entry)? {
        return Ok(None);
    }
    let Some(sought) = S::Adding::sought(db, entry)? else {
        return Ok(None);
    };
    let said = said(sought);
    S::SourceBooks::begin(db, named(entry))?;
    let ask = S::SourceBooks::ask_next(db, named(entry), &said, sources, now())?;
    Ok(ask.map(|ask| (said, ask)))
}

async fn look<S: Services>(api: &Arc<Api<S>>, sources: &[Source], book: Listed) -> Result<()> {
    for _ in 0..MOST_QUESTIONS {
        let (entry, asking) = (book.entry.clone(), sources.to_vec());
        let ask = api
            .db(move |store| store.write(|tx| ask_next::<S>(tx, &entry, &introductions(&asking))))
            .await?;
        let Some((said, ask)) = ask else { break };
        let source = sources.iter().find(|source| source.introduction().id == ask.source);
        let source = Arc::clone(source.ok_or(Error::Internal("a source that was asked is not there"))?);
        let answered = source.books(&ask.question, ask.allowance).await;
        if let Answer::Failed(why) = &answered.answer {
            tracing::info!(source = ask.source, why, "A source could not say which book this is");
        }
        let entry = book.entry.clone();
        api.db(move |store| {
            store.write(|tx| {
                S::Sources::spent(tx, &ask.source, answered.requests, now())?;
                let heard = Heard {
                    ask: &ask,
                    source: source.introduction(),
                    answer: answered.answer,
                };
                Ok(S::SourceBooks::heard(tx, named(&entry), &said, heard, now())?)
            })
        })
        .await?;
    }
    tell(api, sources, book).await
}

async fn tell<S: Services>(api: &Arc<Api<S>>, sources: &[Source], book: Listed) -> Result<()> {
    let (listed, asking) = (book.clone(), sources.to_vec());
    let changed = api
        .db(move |store| store.write(|tx| settle::<S>(tx, &listed, &introductions(&asking), now())))
        .await?;
    if changed {
        api.added_changed();
        if let Some(reader) = &book.reader {
            catalog::native::list(api, reader).await?;
        }
        api.home.catalog_changed();
        api.it_changed_by_itself(book.reader.as_deref(), book.audience);
    }
    api.adding.looking.advice.nudge();
    Ok(())
}

type Deciding = (String, Vec<String>, Option<String>, Option<f64>);

fn deciding<S: Services>(db: &Connection, entry: &str) -> Result<Deciding> {
    let read = S::Adding::unfitted(db, entry)?.unwrap_or_default();
    Ok((read.title, read.authors, read.series, read.number))
}

fn takes_something_away(before: &Deciding, after: &Deciding) -> bool {
    before.0 != after.0
        || (!before.1.is_empty() && before.1 != after.1)
        || (before.2.is_some() && before.2 != after.2)
        || (before.3.is_some() && before.3 != after.3)
}

fn keep_years<S: Services>(db: &Connection, entry: &str, found: &[BookFinding], now: i64) -> Result<()> {
    let Some((_, book)) = S::LibraryCopies::listed(db, NATIVE, entry)? else {
        return Ok(());
    };
    for (origin, _) in S::SourceBooks::names(db)? {
        let told = found.iter().find(|finding| finding.source == origin);
        let learned = Learned {
            book: &book,
            origin: &origin,
            year: told.and_then(|finding| finding.record.first_published),
        };
        S::LibraryFirstPublished::keep_first_published(db, learned, now)?;
    }
    Ok(())
}

fn settle<S: Services>(db: &Connection, listed: &Listed, sources: &[&Introduction], now: i64) -> Result<bool> {
    let entry = listed.entry.as_str();
    if S::Adding::metadata(db, entry)?.is_none() {
        return Ok(false);
    }
    let copy = S::LibraryCopies::listed(db, NATIVE, entry)?.map(|(copy, _)| copy);
    let placed = match &copy {
        Some(copy) => S::LibraryPlacing::placed(db, copy)?,
        None => None,
    };
    let looked = S::SourceBooks::lookup(db, named(entry))?;
    let was_looking = looked.is_none_or(|lookup| lookup.known == Known::Looking);
    let may_ask = placed.as_ref().is_none_or(|placed| !placed.asked && !placed.undone);
    let known = S::SourceBooks::settle(db, named(entry), sources, may_ask, now)?;
    let found = S::SourceBooks::found(db, named(entry))?;
    keep_years::<S>(db, entry, &found, now)?;
    let found: Vec<_> = found.into_iter().map(fields::written).collect();
    let before = deciding::<S>(db, entry)?;
    let changed = S::Adding::looked_up(db, entry, &found, now)?;
    if changed && takes_something_away(&before, &deciding::<S>(db, entry)?) {
        fitting::lift::<S>(db, entry, listed.audience, Lifted::Edited(None), now)?;
    }
    if let Some(copy) = copy.filter(|_| changed || (was_looking && known != Known::Looking)) {
        S::LibraryPlacing::wait(db, &copy)?;
    }
    Ok(changed)
}

pub(super) fn holds<S: Services>(db: &Connection, entry: &str, looks_up: bool) -> Result<bool> {
    let looks_up = looks_up && may_leave::<S>(db, entry)?;
    let lookup = S::SourceBooks::lookup(db, named(entry))?;
    Ok(lookup.map_or(looks_up, |lookup| {
        lookup.asked || (looks_up && lookup.known == Known::Looking)
    }))
}

pub(super) fn edited<S: Services>(db: &Connection, entry: &str, field: &str) -> Result<()> {
    if matches!(field, "title" | "authors") {
        S::SourceBooks::again(db, named(entry), false)?;
    }
    Ok(())
}

pub(super) fn closed<S: Services>(
    db: &Connection,
    reader: &str,
    entry: &str,
    book: &str,
) -> Result<Option<t::AddedBookNotLookedUp>> {
    if may_leave::<S>(db, entry)? {
        return Ok(None);
    }
    Ok(Some(if S::LibraryEvents::private_book(db, reader, book)? {
        t::AddedBookNotLookedUp::KeptFromAi
    } else {
        t::AddedBookNotLookedUp::Unavailable
    }))
}

pub(super) fn shown<S: Services>(
    db: &Connection,
    asked: &Asked<'_>,
    title: &str,
    looks_up: bool,
) -> Result<(Option<t::AddedBookLookup>, Option<t::AddedBookQuestion>)> {
    let looks_up = looks_up && may_leave::<S>(db, asked.entry)?;
    let Some(lookup) = S::SourceBooks::lookup(db, named(asked.entry))? else {
        let starting = t::AddedBookLookup {
            identity: t::AddedBookIdentity::Looking,
            filling: false,
            silent: None,
            nobody_answered: None,
        };
        return Ok((looks_up.then_some(starting), None));
    };
    let identity = match lookup.known {
        Known::Looking if looks_up => t::AddedBookIdentity::Looking,
        Known::Certain => t::AddedBookIdentity::Certain,
        Known::Asking => t::AddedBookIdentity::Asking,
        Known::Looking | Known::Unknown => t::AddedBookIdentity::Unknown,
        Known::Left => return Ok((None, None)),
    };
    let question = lookup
        .question
        .filter(|_| asked.editable)
        .map(|offer| t::AddedBookQuestion {
            id: offer.id,
            about: t::AddedBookAbout::Record,
            subject: title.to_owned(),
            candidates: offer.books.into_iter().map(fields::candidate).collect(),
        });
    let settled = looks_up && identity != t::AddedBookIdentity::Looking;
    let lookup = t::AddedBookLookup {
        filling: looks_up && lookup.filling,
        silent: Some(lookup.silent).filter(|silent| settled && !silent.is_empty()),
        nobody_answered: (settled && identity == t::AddedBookIdentity::Unknown && lookup.nobody_answered)
            .then_some(true),
        identity,
    };
    Ok((Some(lookup), question))
}
