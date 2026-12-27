use wordperch_accounts_api::display::Display as _;
mod excerpt;
mod facts;
mod highlight;
mod progress;
mod rows;
mod when_offline;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_core::utf16;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Whose};
use wordperch_library_api::catalog::query::{Shown, View};
use wordperch_library_api::home::books::Series;
use wordperch_library_api::home::cinema::{Book, CatchUp, Home, Loan, Passage, Returning, Stopped, Summary};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::home::editions::Edition;
use wordperch_library_api::offline;
use wordperch_library_api::{
    catalog::query::QueryCalls as _, catalog::sync::Sync as _, home::books::Books as _, home::cinema::Cinema as _,
    home::editions::Editions as _, loans::Loans as _, notebook::Notebook as _,
};
use wordperch_library_provider_api::AgeLimit;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::stats::StatsCalls as _;
use wordperch_store::{Error, Store, now};

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::browse::joined;
use super::super::catalog::{FirstSync, Reader, Upstream, arriving, combined, reader};
use super::super::key_limit::{Kept, KeyLimit};
use super::super::script_keys::carried;
use super::super::support::{error, query as param};
use super::super::{chapter_names, helpers};
use super::{State, live};
use crate::{Ports, Services};
use facts::with_facts;
use progress::in_progress;
pub(super) use progress::{Listed, last_read};
use rows::{catch_up, shelves};
use when_offline::offline_home;

pub(super) struct Ask {
    pub(super) reader: Reader,
    libraries: Vec<(String, String)>,
    pub(super) age: Option<AgeLimit>,
    can_read: bool,
    view: View,
    pub(super) shown: Shown,
    rows: Vec<Series>,
    authors: HashMap<String, Option<String>>,
    pub(super) edition: Option<Edition>,
    pub(super) day: Date,
    pub(super) wpm: Option<i64>,
    pub(super) keeps: bool,
    source: Source,
    first: FirstSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Catalogue,
    Live,
    Search { ready: bool },
}

impl Source {
    const fn ready(self) -> bool {
        matches!(self, Self::Catalogue | Self::Search { ready: true })
    }

    const fn searching(self) -> bool {
        matches!(self, Self::Search { .. })
    }
}

impl Ask {
    fn cover(&self, id: &str) -> String {
        if self.reader.device.is_some() {
            format!("display/covers/{id}")
        } else {
            format!("books/{id}/cover")
        }
    }

    fn library(&self, id: &str) -> Option<&str> {
        self.libraries
            .iter()
            .find(|(l, _)| l == id)
            .map(|(_, name)| name.as_str())
    }

    pub(super) fn library_ids(&self) -> Vec<String> {
        self.libraries.iter().map(|(id, _)| id.clone()).collect()
    }
}

fn int(parts: &Parts, name: &str) -> Option<i64> {
    let value = param(&parts.uri, name)?;
    wordperch_core::java::number::to_int_or_null(&value).map(i64::from)
}

const MAX_QUERY: usize = 100;

#[derive(Debug, Serialize)]
struct WithHelpers {
    #[serde(flatten)]
    home: Home,
    #[serde(skip_serializing_if = "Option::is_none")]
    helpers: Option<wordperch_contract::types::HomeHelpers>,
}

pub(super) async fn home<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let query = utf16::trim(&param(&parts.uri, "query").unwrap_or_default()).to_owned();
    if !display && utf16::utf16_len(&query) > MAX_QUERY {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_catalog_query",
        )));
    }
    let token = early(token(api, parts, display).await)?;
    let (wpm, offset) = (int(parts, "wpm"), int(parts, "utcOffset"));
    let reader = reader(api, token, display).await?;
    let searching = !query.is_empty();
    let upstream = combined(api, &reader).await;
    let multiple = upstream.as_ref().is_ok_and(|u| joined(u, &reader));
    let age = upstream.as_ref().ok().and_then(|u| u.age);
    let is_ready = multiple || ready(api, &reader, age).await?;
    let snapshot = is_ready
        && (!searching
            || multiple
            || reader.connection.starts_with("member-")
            || reader.connection == wordperch_folders_api::NATIVE);
    let listed = match upstream {
        Ok(upstream) if snapshot => {
            let view = upstream.view();
            newest(api, &reader, &view, &upstream.libraries, &query)
                .await
                .map(|rows| (upstream, rows))
        }
        Ok(upstream) => live::rows(api, &reader, &upstream, &query)
            .await
            .map(|rows| (upstream, rows)),
        Err(stop) => Err(stop),
    };
    let (upstream, (rows, authors)) = match listed {
        Ok(listed) => listed,
        Err(Stop::Library(code)) if !searching && offline::DOWN.contains(&code) && reader.key_libraries.is_none() => {
            return offline_home(api, reader, code).await;
        }
        Err(stop) => return Err(stop),
    };
    let helped = snapshot && !searching && !carried(parts);
    let mut ask = Ask {
        first: still_arriving(api, &upstream, is_ready && !multiple).await?,
        view: upstream.view(),
        shown: Shown::default(),
        libraries: upstream.libraries,
        age: upstream.age,
        can_read: upstream.can_download,
        rows,
        authors,
        edition: None,
        day: Date::of_epoch_day(0).unwrap_or_else(|| Date::of(1970, 1, 1)),
        wpm,
        keeps: true,
        source: match (searching, is_ready) {
            (true, ready) => Source::Search { ready },
            (false, true) => Source::Catalogue,
            (false, false) => Source::Live,
        },
        reader,
    };
    if snapshot {
        (ask.day, ask.edition) = edition(api, &ask.reader, offset).await?;
    }
    let state = Arc::clone(api);
    let (mut home, shows, ask) = api
        .db(move |store| {
            let home = filled::<S>(store, &state.home, &mut ask)?;
            let shows = if helped {
                store.read(|db| Ok::<_, Error>(helpers::shows::<S>(db, &ask.reader)))?
            } else {
                helpers::Shows::Nothing
            };
            Ok((home, shows, ask))
        })
        .await?;
    chapter_names::home(api, &mut home).await;
    let helpers = helpers::on_home(api, parts, ask.reader, ask.view, shows).await;
    Ok(ok(&WithHelpers { home, helpers }))
}

fn filled<S: Services>(store: &Store, state: &State, ask: &mut Ask) -> wordperch_store::Result<Home> {
    let with_own = |db: &Connection, ask: &Ask| {
        let home = assemble::<S>(db, state, ask)?;
        with_facts::<S>(db, &ask.reader.grant.id, Some((state, ask)), home)
    };
    if !ask.source.ready() {
        return store.write(|tx| with_own(tx, ask));
    }
    ask.shown = store.read(|db| Ok::<_, Error>(S::LibraryCatalogQuery::view_shown(&ask.view, db)?))?;
    let mut home = store.read(|db| with_own(db, ask))?;
    if ask.source == Source::Catalogue {
        home.highlight = highlight::brought_back::<S>(store, ask)?;
    }
    Ok(home)
}

async fn still_arriving<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
    synced: bool,
) -> Result<FirstSync, Stop> {
    if synced {
        return Ok(FirstSync::default());
    }
    arriving(api, upstream).await
}

async fn ready<S: Services>(api: &Arc<Api<S>>, reader: &Reader, age: Option<AgeLimit>) -> Result<bool, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::browsable(db, &p, &c, age)?)))
        .await?)
}

type SeriesRows = (Vec<Series>, HashMap<String, Option<String>>);

fn matching<S: Services>(db: &Connection, view: &View, text: String) -> wordperch_store::Result<SeriesRows> {
    let filter = wordperch_library_api::catalog::query::Query {
        text: Some(text),
        limit: 48,
        ..Default::default()
    };
    let books = S::LibraryCatalogQuery::view_books(view, db, &filter)?;
    let mut rows = Vec::new();
    let mut authors = HashMap::new();
    for book in books.rows {
        let author = book.author().map(str::to_owned);
        if authors.insert(book.upstream_series.clone(), author).is_none() {
            rows.push(Series {
                id: book.upstream_series,
                library_id: book.library_id,
                name: book.series_name.unwrap_or(book.title),
            });
        }
    }
    Ok((rows, authors))
}

async fn newest<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    view: &View,
    libraries: &[(String, String)],
    query: &str,
) -> Result<SeriesRows, Stop> {
    if libraries.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }
    let (p, view) = (reader.grant.id.clone(), view.clone());
    let query = query.to_owned();
    let ids: Vec<String> = libraries.iter().map(|(id, _)| id.clone()).collect();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !query.is_empty() {
                    return matching::<S>(db, &view, query);
                }
                let mut in_progress = Vec::new();
                for scope in &view.sources {
                    let source = &scope.connection;
                    in_progress.extend(
                        S::LibraryHomeBooks::in_progress(db, &p, source)?
                            .into_iter()
                            .map(|id| wordperch_library_api::catalog::query::scoped(source, &id)),
                    );
                }
                let recent = S::LibraryHomeBooks::newest_series(db, &view, 48, None)?;
                let missing: Vec<String> = in_progress
                    .into_iter()
                    .filter(|id| recent.iter().all(|(s, _)| s.id != *id))
                    .collect();
                let count = i64::try_from(missing.len()).unwrap_or(i64::MAX);
                let mut reading = S::LibraryHomeBooks::newest_series(db, &view, count, Some(&missing))?;
                reading.sort_by_key(|(s, _)| missing.iter().position(|m| *m == s.id));
                let all: Vec<(Series, Option<String>)> = reading
                    .into_iter()
                    .chain(recent)
                    .filter(|(s, _)| ids.contains(&s.library_id))
                    .collect();
                let authors = all.iter().map(|(s, a)| (s.id.clone(), a.clone())).collect();
                Ok((all.into_iter().map(|(s, _)| s).collect(), authors))
            })
        })
        .await?)
}

async fn edition<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    offset: Option<i64>,
) -> Result<(Date, Option<Edition>), Stop> {
    let connection = reader.connection.clone();
    let now = now();
    let day = match offset.filter(|o| (-840..=840).contains(o)) {
        Some(minutes) => Date::at(now, i32::try_from(minutes * 60).unwrap_or(0)),
        None => S::LibraryHomeEditions::today(now),
    };
    let edition = api
        .db(move |store| {
            if let Some(kept) = store.read(|db| S::LibraryHomeEditions::kept(db, day))? {
                return Ok(kept);
            }
            store.write(|tx| S::LibraryHomeEditions::for_day(tx, &connection, day, now))
        })
        .await
        .ok();
    Ok((day, edition))
}

fn started(summaries: &HashMap<String, Summary>, book: &Book) -> bool {
    summaries.get(&book.id).is_some_and(|s| s.checkpoint) && book.progress_percent < 100
}

fn without(books: Vec<Book>, featured: Option<&Book>) -> Vec<Book> {
    books
        .into_iter()
        .filter(|b| Some(&b.id) != featured.map(|f| &f.id))
        .collect()
}

fn leave_off<S: Services>(db: &Connection, principal: &str) -> rusqlite::Result<HashSet<String>> {
    let mut out: HashSet<String> = S::ReadingMarks::marked(db, principal, "finished")?
        .into_iter()
        .collect();
    out.extend(S::ReadingMarks::marked(db, principal, "hidden")?);
    Ok(out)
}

fn device_name<S: Services>(db: &Connection, reader: &Reader) -> wordperch_store::Result<Option<String>> {
    let Some(device) = &reader.device else {
        return Ok(None);
    };
    S::AccountsDisplay::device_name(db, device)
}

fn assemble<S: Services>(tx: &Connection, state: &State, ask: &Ask) -> wordperch_store::Result<Home> {
    let principal = &ask.reader.grant.id;
    let now = now();
    if !S::AccountsReader::still_current(tx, &ask.reader.grant, &ask.reader.connection, now)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let every = if ask.source.ready() {
        super::curated::every::<S>(state, tx, ask.keeps)?
    } else {
        Arc::default()
    };
    let listed = in_progress::<S>(tx, ask, &every)?;
    let leave_off = leave_off::<S>(tx, principal)?;
    let curated = if ask.source == Source::Catalogue {
        super::curated::rows::<S>(state, tx, ask, &listed, &every, now)?
    } else {
        Arc::default()
    };
    let shelved: HashSet<&String> = curated
        .iter()
        .find(|(row, _)| row.id == "shelf")
        .map_or_else(HashSet::new, |(row, _)| row.books.iter().collect());
    let borrowed = if ask.source.searching() {
        Vec::new()
    } else {
        borrowed::<S>(tx, ask, now)?
    };
    let reading = reading_order(&listed, &borrowed, &leave_off, &shelved);
    let up_next = up_next::<S>(tx, ask, &listed, &reading, &borrowed)?;
    let hidden: HashSet<String> = if ask.source.searching() {
        HashSet::new()
    } else {
        S::ReadingMarks::marked(tx, principal, "hidden")?.into_iter().collect()
    };
    let shown = |book: &Book| !hidden.contains(&book.id);
    let featured = reading
        .first()
        .or_else(|| up_next.first())
        .or_else(|| listed.books.iter().find(|b| shown(b) && !leave_off.contains(&b.id)))
        .cloned()
        .map(|book| returning::<S>(tx, principal, book, now))
        .transpose()?;
    let mut catch_up = match featured.as_ref().filter(|f| f.edition_id.is_some()) {
        Some(book) => catch_up::<S>(tx, principal, book)?,
        None => Vec::new(),
    };
    let kept = KeyLimit::of(&ask.view).kept::<S>(tx, principal)?;
    catch_up.extend(cards_due::<S>(tx, principal, now, &kept)?);
    let rows = shelves::<S>(
        tx,
        ask,
        &listed,
        &curated,
        borrowed.into_iter().map(|(b, _)| b).collect(),
    )?;
    let passage = passage::<S>(tx, &listed.summaries, featured.as_ref())?;
    Ok(Home {
        device_name: device_name::<S>(tx, &ask.reader)?,
        reader_name: ask.reader.grant.name.clone(),
        can_read: ask.can_read,
        books: listed.books.iter().filter(|b| shown(b)).cloned().collect(),
        notes: S::LibraryNotebook::brief(tx, principal, 24, kept.books())?,
        presentation: None,
        reading: without(reading, featured.as_ref()),
        up_next: without(up_next, featured.as_ref()),
        featured,
        catch_up,
        passage,
        shelves: rows,
        highlight: None,
        library_offline: false,
        no_library: ask.libraries.is_empty(),
        arriving: ask.first.arriving,
        arriving_from: ask.first.from.clone(),
        silent_for_a_while: ask.first.silent_for_a_while,
    })
}

fn returning<S: Services>(tx: &Connection, principal: &str, book: Book, now: i64) -> wordperch_store::Result<Book> {
    let (Some(edition), Some(href)) = (&book.edition_id, &book.section_href) else {
        return Ok(book);
    };
    let visits = S::ReadingStats::visits(tx, principal, &book.id, now)?;
    let whose = Whose {
        reader: principal,
        book: &book.id,
        edition,
    };
    let again = visits.finished || S::AiReturning::whole::<Ports<S>>(tx, whose)?;
    let sentence = if again {
        None
    } else {
        S::AiReturning::sentence::<Ports<S>>(tx, whose)?
    };
    let returning = Returning {
        last_read_at: visits.last,
        minutes_read: visits.minutes,
        again,
        stopped: Some(Stopped {
            href: href.clone(),
            offset: book.offset,
            chapter: book.chapter,
        }),
        sentence,
    };
    Ok(Book {
        returning: Some(returning),
        ..book
    })
}

fn reading_order(
    listed: &Listed,
    borrowed: &[(Book, Option<i64>)],
    leave_off: &HashSet<String>,
    shelved: &HashSet<&String>,
) -> Vec<Book> {
    let mut reading: Vec<(Book, i64)> = listed.started.iter().chain(&listed.kavita_only).cloned().collect();
    reading.extend(
        borrowed
            .iter()
            .filter(|(_, s)| s.is_some())
            .map(|(b, s)| (b.clone(), s.unwrap_or(0))),
    );
    let recency = |b: &Book| listed.summaries.get(&b.id).map_or(0, |s| s.recency);
    reading.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| recency(&b.0).cmp(&recency(&a.0))));
    reading
        .into_iter()
        .map(|(b, at)| Book {
            last_read_at: (at > 0).then_some(at),
            ..b
        })
        .filter(|b| !leave_off.contains(&b.id) && !shelved.contains(&b.id))
        .collect()
}

fn cards_due<S: Services>(
    tx: &Connection,
    principal: &str,
    now: i64,
    kept: &Kept,
) -> wordperch_store::Result<Option<CatchUp>> {
    let due = S::LibraryNotebook::cards_due(tx, principal, now, kept.books())?;
    Ok((due > 0).then(|| CatchUp {
        kind: "cards",
        title: if due == 1 {
            "1 card due".to_owned()
        } else {
            format!("{due} cards due")
        },
        body: "Review flashcards".into(),
    }))
}

fn borrowed<S: Services>(tx: &Connection, ask: &Ask, now: i64) -> wordperch_store::Result<Vec<(Book, Option<i64>)>> {
    let principal = &ask.reader.grant.id;
    let lent = S::LibraryLoans::borrowed(tx, principal, now)?;
    let ids: Vec<String> = lent.iter().map(|l| l.book.clone()).collect();
    let summaries = S::LibraryHomeCinema::summaries(tx, principal, &ids)?;
    let mut out = Vec::new();
    for loan in lent {
        if !S::LibraryCatalogQuery::view_borrows(&ask.view, tx, &loan.lender, &loan.book)? {
            continue;
        }
        let Some(b) = S::LibraryCatalogQuery::book_of(tx, &loan.lender, &loan.book)? else {
            continue;
        };
        let mut book = Book::cinema(
            &loan.book,
            &b.title,
            "Borrowed",
            summaries.get(&loan.book),
            ask.cover(&loan.book),
        );
        book.author = b.author().map(str::to_owned);
        book.loan = Some(Loan {
            id: loan.id.clone(),
            lender: S::LibraryLoans::reader_name(tx, &loan.lender)?,
            due_at: loan.due_at,
            can_renew: !loan.renewed,
        });
        let book = progress::placed::<S>(tx, principal, book, summaries.get(&loan.book), ask.view.limit())?;
        let at = started(&summaries, &book).then(|| summaries.get(&book.id).map_or(0, |s| s.saved_at));
        out.push((book, at));
    }
    Ok(out)
}

fn up_next<S: Services>(
    tx: &Connection,
    ask: &Ask,
    listed: &Listed,
    reading: &[Book],
    borrowed: &[(Book, Option<i64>)],
) -> wordperch_store::Result<Vec<Book>> {
    let mut out = Vec::new();
    let queued = S::ReadingMarks::marked(tx, &ask.reader.grant.id, "next")?;
    for id in queued.iter().filter(|id| reading.iter().all(|b| b.id != **id)).take(12) {
        if let Some(book) = listed.books.iter().find(|b| b.id == *id) {
            out.push(book.clone());
        } else if let Some((lent, _)) = borrowed.iter().find(|(lent, _)| lent.id == *id) {
            out.push(lent.clone());
        } else if let Some(b) = S::LibraryCatalogQuery::view_book(&ask.view, tx, &ask.reader.grant.id, id)? {
            let library = ask.library(&b.library_id).unwrap_or_default();
            let summary = listed.summaries.get(&b.id);
            let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
            book.author = b.author().map(str::to_owned);
            out.push(progress::placed::<S>(
                tx,
                &ask.reader.grant.id,
                book,
                summary,
                ask.view.limit(),
            )?);
        }
    }
    Ok(out)
}

fn passage<S: Services>(
    tx: &Connection,
    summaries: &HashMap<String, Summary>,
    featured: Option<&Book>,
) -> wordperch_store::Result<Option<Passage>> {
    let Some(featured) = featured else {
        return Ok(None);
    };
    let Some(s) = summaries
        .get(&featured.id)
        .filter(|s| s.checkpoint && s.href == featured.section_href)
    else {
        return Ok(None);
    };
    let Some(href) = &s.href else {
        return Ok(None);
    };
    Ok(
        S::LibraryHomeCinema::passage_at(tx, &s.edition, href, s.offset)?.map(|text| Passage {
            text,
            chapter: s.position.chapter,
        }),
    )
}
