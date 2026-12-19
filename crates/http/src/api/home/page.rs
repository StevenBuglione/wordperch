#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]
mod excerpt;
mod rows;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::{Connection, OptionalExtension as _};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_core::reading::kavita::{KavitaProgress, kavita_place, kavita_time};
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::home::books;
use wordperch_library_api::home::books::Series;
use wordperch_library_api::home::cinema::{Book, CatchUp, Home, Loan, Passage, Summary};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::home::editions::Edition;
use wordperch_library_api::offline;
use wordperch_library_api::{
    catalog::query::QueryCalls as _, catalog::sync::Sync as _, copies::Copies as _, home::books::Books as _,
    home::cinema::Cinema as _, home::editions::Editions as _, loans::Loans as _, notebook::Notebook as _,
    offline::Offline as _,
};
use wordperch_library_provider_api::AgeLimit;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::position::Position as _;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::catalog::{Reader, reader, with_upstream};
use super::super::support::{error, query as param};
use super::{State, live};
use crate::Services;
use rows::{catch_up, shelves};

pub(super) struct Ask {
    pub(super) reader: Reader,
    libraries: Vec<(String, String)>,
    pub(super) age: Option<AgeLimit>,
    can_read: bool,
    view: View,
    rows: Vec<Series>,
    authors: HashMap<String, Option<String>>,
    pub(super) edition: Option<Edition>,
    pub(super) day: Date,
    pub(super) wpm: Option<i64>,
    pub(super) keeps: bool,
    source: Source,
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
    let is_ready = ready(api, &reader).await?;
    let snapshot = !searching && is_ready;
    let upstream = with_upstream(api, &reader).await;
    let listed = match upstream {
        Ok(upstream) if snapshot => {
            let view = upstream.view::<S>(&reader.connection);
            newest(api, &reader, &view, &upstream.libraries)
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
        Err(Stop::Library(code)) if !searching && offline::DOWN.contains(&code) => {
            return offline_home(api, reader).await;
        }
        Err(stop) => return Err(stop),
    };
    let mut ask = Ask {
        view: upstream.view::<S>(&reader.connection),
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
    let api2 = api.clone();
    let home = api
        .db(move |store| store.write(|tx| assemble::<S>(tx, &api2.home, &ask)))
        .await?;
    Ok(ok(&home))
}

async fn ready<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<bool, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::ready(db, &p, &c)?)))
        .await?)
}

async fn newest<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    view: &View,
    libraries: &[(String, String)],
) -> Result<(Vec<Series>, HashMap<String, Option<String>>), Stop> {
    if libraries.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }
    let (p, c, view) = (reader.grant.id.clone(), reader.connection.clone(), view.clone());
    let ids: Vec<String> = libraries.iter().map(|(id, _)| id.clone()).collect();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let in_progress = S::LibraryHomeBooks::in_progress(db, &p, &c)?;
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
        .db(move |store| store.write(|tx| S::LibraryHomeEditions::for_day(tx, &connection, day, now)))
        .await
        .ok();
    Ok((day, edition))
}

async fn offline_home<S: Services>(api: &Arc<Api<S>>, reader: Reader) -> Result<Response, Stop> {
    let originals = api.prepare.dirs.originals();
    let home = api
        .db(move |store| {
            store.read(|db| {
                let now = now();
                if !S::AccountsReader::still_current(db, &reader.grant, &reader.connection, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mut readable = Vec::new();
                for (work, title) in S::LibraryOffline::books(db, &reader.grant.id, now)? {
                    if S::LibraryOffline::copy(db, &work, &originals)?.is_some() {
                        readable.push((work, title));
                    }
                }
                let ids: Vec<String> = readable.iter().map(|(w, _)| w.clone()).collect();
                let summaries = S::LibraryHomeCinema::summaries(db, &reader.grant.id, &ids)?;
                let device = reader.device.is_some();
                let mut list = Vec::new();
                for (work, title) in &readable {
                    let cover = if device {
                        format!("display/covers/{work}")
                    } else {
                        format!("books/{work}/cover")
                    };
                    let mut book = Book::cinema(work, title, "", summaries.get(work), cover);
                    book.author = S::LibraryCatalogQuery::book(db, &reader.connection, work)?
                        .and_then(|b| b.author().map(str::to_owned));
                    list.push(book);
                }
                let leave_off = leave_off::<S>(db, &reader.grant.id)?;
                let mut reading: Vec<Book> = list
                    .iter()
                    .filter(|b| started(&summaries, b) && !leave_off.contains(&b.id))
                    .cloned()
                    .collect();
                reading.sort_by_key(|b| std::cmp::Reverse(summaries.get(&b.id).map_or(0, |s| s.recency)));
                let featured = reading
                    .first()
                    .or_else(|| list.iter().find(|b| !leave_off.contains(&b.id)))
                    .cloned();
                Ok(Home {
                    device_name: device_name(db, &reader)?,
                    reader_name: reader.grant.name.clone(),
                    can_read: true,
                    reading: without(reading, featured.as_ref()),
                    featured,
                    books: list,
                    notes: S::LibraryNotebook::brief(db, &reader.grant.id, 24)?,
                    presentation: None,
                    up_next: Vec::new(),
                    catch_up: Vec::new(),
                    passage: None,
                    shelves: Vec::new(),
                    library_offline: true,
                    no_library: false,
                })
            })
        })
        .await?;
    Ok(ok(&home))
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

fn device_name(db: &Connection, reader: &Reader) -> rusqlite::Result<Option<String>> {
    let Some(device) = &reader.device else {
        return Ok(None);
    };
    db.query_row("SELECT name FROM display_device WHERE id=?", [device], |r| r.get(0))
        .optional()
}

pub(super) type Progress = HashMap<String, KavitaProgress>;

pub(super) fn last_read(progress: &Progress, id: &str) -> i64 {
    kavita_time(progress.get(id).and_then(|p| p.last_read_at.as_deref()))
}

fn at_kavita<S: Services>(
    db: &Connection,
    book: Book,
    summary: &Summary,
    progress: Option<&KavitaProgress>,
) -> wordperch_store::Result<Book> {
    let hrefs = S::ReadingPosition::section_hrefs(db, &summary.edition)?;
    let Some(place) = kavita_place(&hrefs, progress) else {
        return Ok(book);
    };
    let at = S::LibraryHomeCinema::position(db, &summary.edition, Some(&place.href), 0)?;
    Ok(book.at(place.href, &at))
}

pub(super) struct Listed {
    books: Vec<Book>,
    summaries: HashMap<String, Summary>,
    pub(super) progress: Progress,
    pub(super) ordered: Vec<(String, KavitaProgress)>,
    pub(super) started: Vec<(Book, i64)>,
    pub(super) kavita_only: Vec<(Book, i64)>,
}

fn listed<S: Services>(
    tx: &Connection,
    ask: &Ask,
    every: &[books::Book],
) -> wordperch_store::Result<(Vec<Book>, HashMap<String, Summary>)> {
    let (by_id, by_series) = S::LibraryHomeBooks::index(every);
    let (connection, libraries) = (&ask.reader.connection, ask.library_ids());
    let mut paired: Vec<(String, &Series)> = Vec::new();
    for row in &ask.rows {
        let first = match S::LibraryCopies::first_of(tx, connection, &row.id)? {
            Some(copy) => copy.work,
            None => S::LibraryCopies::find_or_create(tx, connection, &row.id, "0", now(), || Ok(None))?.work,
        };
        let all: Vec<String> = by_series
            .get(S::LibraryCatalogQuery::qualify(&row.id).as_str())
            .map_or_else(Vec::new, |list| {
                list.iter()
                    .filter(|b| b.allowed(&libraries, ask.age))
                    .take(60)
                    .map(|b| b.id.clone())
                    .collect()
            });
        let ids = if all.len() > 1 { all } else { vec![first] };
        for id in ids {
            if paired.iter().all(|(known, _)| *known != id) {
                paired.push((id, row));
            }
        }
    }
    let ids: Vec<String> = paired.iter().map(|(id, _)| id.clone()).collect();
    let summaries = S::LibraryHomeCinema::summaries(tx, &ask.reader.grant.id, &ids)?;
    let mut list = Vec::with_capacity(paired.len());
    for (id, row) in &paired {
        let known = match by_id.get(id.as_str()) {
            Some(b) => Some(b.title.clone()),
            None if !ask.source.ready() => S::LibraryCatalogQuery::book(tx, connection, id)?.map(|b| b.title),
            None => None,
        };
        let title = known
            .filter(|t| !utf16::is_blank(t))
            .unwrap_or_else(|| row.name.clone());
        let library = ask.library(&row.library_id).unwrap_or_default();
        let mut book = Book::cinema(id, &title, library, summaries.get(id), ask.cover(id));
        if book.author.is_none() {
            book.author = ask.authors.get(&row.id).cloned().flatten();
        }
        list.push(book);
    }
    Ok((list, summaries))
}

fn in_progress<S: Services>(tx: &Connection, ask: &Ask, every: &[books::Book]) -> wordperch_store::Result<Listed> {
    let (list, summaries) = listed::<S>(tx, ask, every)?;
    let principal = &ask.reader.grant.id;
    let ordered = if ask.source == Source::Catalogue {
        S::LibraryHomeBooks::kavita_progress(tx, principal, &ask.reader.connection)?
    } else {
        Vec::new()
    };
    let progress: Progress = ordered.iter().cloned().collect();
    let mut started = Vec::new();
    for book in list.iter().filter(|b| started_book(&summaries, b)) {
        let s = &summaries[&book.id];
        let kept = progress.get(&book.id);
        let newer = kept.filter(|p| p.pages > 0 && last_read(&progress, &book.id) > s.saved_at);
        let shown = match newer {
            Some(p) => at_kavita::<S>(tx, book.clone(), s, Some(p))?,
            None => book.clone(),
        };
        started.push((shown, s.saved_at.max(last_read(&progress, &book.id))));
    }
    let mut elsewhere: Vec<&(String, KavitaProgress)> = ordered
        .iter()
        .filter(|(_, p)| p.pages > 0 && p.pages_read < p.pages)
        .collect();
    elsewhere.sort_by(|a, b| {
        let at = |p: &KavitaProgress| p.last_read_at.clone().unwrap_or_default();
        utf16::compare(&at(&b.1), &at(&a.1))
    });
    let mut kavita_only = Vec::new();
    for (id, p) in elsewhere {
        let Some(b) = S::LibraryCatalogQuery::book(tx, &ask.reader.connection, id)?
            .filter(|b| S::LibraryCatalogQuery::view_allows(&ask.view, b))
        else {
            continue;
        };
        if started.iter().any(|(s, _)| s.id == b.id) {
            continue;
        }
        let summary = summaries.get(&b.id);
        let library = ask.library(&b.library_id).unwrap_or_default();
        let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
        book.author = b.author().map(str::to_owned);
        book.progress_percent = (p.pages_read.wrapping_mul(100) / p.pages).clamp(1, 99);
        if let Some(s) = summary {
            book = at_kavita::<S>(tx, book, s, progress.get(&b.id))?;
        }
        kavita_only.push((book, last_read(&progress, &b.id)));
    }
    Ok(Listed {
        books: list,
        summaries,
        progress,
        ordered,
        started,
        kavita_only,
    })
}

fn started_book(summaries: &HashMap<String, Summary>, book: &Book) -> bool {
    started(summaries, book)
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
    let mut reading: Vec<(Book, i64)> = listed.started.iter().chain(&listed.kavita_only).cloned().collect();
    reading.extend(
        borrowed
            .iter()
            .filter(|(_, s)| s.is_some())
            .map(|(b, s)| (b.clone(), s.unwrap_or(0))),
    );
    let recency = |b: &Book| listed.summaries.get(&b.id).map_or(0, |s| s.recency);
    reading.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| recency(&b.0).cmp(&recency(&a.0))));
    let reading: Vec<Book> = reading
        .into_iter()
        .map(|(b, _)| b)
        .filter(|b| !leave_off.contains(&b.id) && !shelved.contains(&b.id))
        .collect();
    let up_next = up_next::<S>(tx, ask, &listed, &reading)?;
    let hidden: HashSet<String> = if ask.source.searching() {
        HashSet::new()
    } else {
        S::ReadingMarks::marked(tx, principal, "hidden")?.into_iter().collect()
    };
    let featured = reading
        .first()
        .or_else(|| up_next.first())
        .or_else(|| {
            listed
                .books
                .iter()
                .find(|b| !hidden.contains(&b.id) && !leave_off.contains(&b.id))
        })
        .cloned();
    let mut catch_up = match featured.as_ref().filter(|f| f.edition_id.is_some()) {
        Some(book) => catch_up::<S>(tx, principal, book)?,
        None => Vec::new(),
    };
    catch_up.extend(cards_due(tx, principal, now)?);
    let rows = shelves::<S>(
        tx,
        ask,
        &listed,
        &curated,
        borrowed.into_iter().map(|(b, _)| b).collect(),
    )?;
    let passage = passage::<S>(tx, &listed.summaries, featured.as_ref())?;
    Ok(Home {
        device_name: device_name(tx, &ask.reader)?,
        reader_name: ask.reader.grant.name.clone(),
        can_read: ask.can_read,
        books: listed
            .books
            .iter()
            .filter(|b| !hidden.contains(&b.id))
            .cloned()
            .collect(),
        notes: S::LibraryNotebook::brief(tx, principal, 24)?,
        presentation: None,
        reading: without(reading, featured.as_ref()),
        up_next: without(up_next, featured.as_ref()),
        featured,
        catch_up,
        passage,
        shelves: rows,
        library_offline: false,
        no_library: ask.libraries.is_empty(),
    })
}

fn cards_due(tx: &Connection, principal: &str, now: i64) -> wordperch_store::Result<Option<CatchUp>> {
    let due: i64 = tx.query_row(
        "SELECT count(*) FROM ai_card_review WHERE principal_id=? AND due_at<=?",
        rusqlite::params![principal, now],
        |r| r.get(0),
    )?;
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
        let Some(b) = S::LibraryCatalogQuery::book(tx, &ask.reader.connection, &loan.book)? else {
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
) -> wordperch_store::Result<Vec<Book>> {
    let mut out = Vec::new();
    let queued = S::ReadingMarks::marked(tx, &ask.reader.grant.id, "next")?;
    for id in queued.iter().filter(|id| reading.iter().all(|b| b.id != **id)).take(12) {
        if let Some(book) = listed.books.iter().find(|b| b.id == *id) {
            out.push(book.clone());
        } else if let Some(b) = S::LibraryCatalogQuery::book(tx, &ask.reader.connection, id)? {
            let library = ask.library(&b.library_id).unwrap_or_default();
            let mut book = Book::cinema(&b.id, &b.title, library, listed.summaries.get(&b.id), ask.cover(&b.id));
            book.author = b.author().map(str::to_owned);
            out.push(book);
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
