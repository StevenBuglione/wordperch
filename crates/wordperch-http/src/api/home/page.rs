//! A reader's or a paired TV's Home (Kotlin `Library.home` and `offlineHome`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, now, reader as readers};
use wordperch_domain::kotlin;
use wordperch_domain::reading::kavita::{KavitaProgress, kavita_place, kavita_time};
use wordperch_library::catalog::query::{self, View};
use wordperch_library::catalog::sync;
use wordperch_library::home::books::{self, Series};
use wordperch_library::home::cinema::{self, Book, CatchUp, Home, Loan, Passage, Shelf, Summary};
use wordperch_library::home::date::Date;
use wordperch_library::home::editions::{self, Edition};
use wordperch_library::{notebook, notes, offline};
use wordperch_library_protocol::AgeLimit;
use wordperch_reading::{marks, position};
use wordperch_study::enrichments;

use super::super::Api;
use super::super::account::{Stop, early, ok, token};
use super::super::catalog::{Reader, reader, with_upstream};
use super::super::support::{error, query as param};
use super::{State, live};

/// What one Home is built from, once Kavita has said what the reader may see.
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
    /// Whether Home may keep what it built for the next request: not while Kotlin writes the catalogue.
    pub(super) keeps: bool,
    /// Where the rows came from, which decides what else Home shows.
    source: Source,
}

/// Where Home's rows came from (Kotlin's `snapshot`, `ready` and `trimmed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// The reader's catalogue (#77): Home has everything.
    Catalogue,
    /// Kavita's newest series, before the reader's first sync finishes: no curated rows or Kavita progress.
    Live,
    /// Kavita's search: no curated rows, Kavita progress, borrowed or hidden books. Once the catalogue is in, each
    /// series stands for its books.
    Search { ready: bool },
}

impl Source {
    /// Whether the reader's catalogue is in: each listed series then stands for its books, under their own titles.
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

/// A query parameter as `toIntOrNull()` reads it, digits of every script included.
fn int(parts: &Parts, name: &str) -> Option<i64> {
    let value = param(&parts.uri, name)?;
    wordperch_domain::java::number::to_int_or_null(&value).map(i64::from)
}

/// The longest search a reader's Home takes, trimmed, in UTF-16 units.
const MAX_QUERY: usize = 100;

/// `GET /api/v2/home` and `GET /api/v2/display/home`. A reader's search too long is refused before anything else (a
/// query Netty can't decode is refused before any route); a TV's is never too long.
pub(super) async fn home(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let query = kotlin::trim(&param(&parts.uri, "query").unwrap_or_default()).to_owned();
    if !display && kotlin::utf16_len(&query) > MAX_QUERY {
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
    // Once the reader's catalogue is in, Home's rows come from it (#77); before that, and for a search, from Kavita.
    let snapshot = !searching && is_ready;
    let upstream = with_upstream(api, &reader).await;
    let listed = match upstream {
        Ok(upstream) if snapshot => {
            let view = upstream.view(&reader.connection);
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
        // The library can't be reached: Home shows what the reader can still read here, unless they searched.
        Err(Stop::Library(code)) if !searching && offline::DOWN.contains(&code) => {
            return offline_home(api, reader).await;
        }
        Err(stop) => return Err(stop),
    };
    let mut ask = Ask {
        view: upstream.view(&reader.connection),
        libraries: upstream.libraries,
        age: upstream.age,
        can_read: upstream.can_download,
        rows,
        authors,
        edition: None,
        day: Date::of_epoch_day(0).unwrap_or_else(|| Date::of(1970, 1, 1)),
        wpm,
        keeps: api.config.catalog_syncs,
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
        .db(move |store| store.write(|tx| assemble(tx, &api2.home, &ask)))
        .await?;
    Ok(ok(&home))
}

async fn ready(api: &Arc<Api>, reader: &Reader) -> Result<bool, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(sync::ready(db, &p, &c)?)))
        .await?)
}

/// Home's newest series and those being read, from the catalogue (#77), each with its main writer.
async fn newest(
    api: &Arc<Api>,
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
                let in_progress = books::in_progress(db, &p, &c)?;
                let recent = books::newest_series(db, &view, 48, None)?;
                let missing: Vec<String> = in_progress
                    .into_iter()
                    .filter(|id| recent.iter().all(|(s, _)| s.id != *id))
                    .collect();
                let count = i64::try_from(missing.len()).unwrap_or(i64::MAX);
                let mut reading = books::newest_series(db, &view, count, Some(&missing))?;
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

/// The reader's day, from their clock's offset when it is a real one (`readerDay`), and its household edition, made
/// and kept on its own before Home's transaction opens. Without one, Home leaves out the themed rows.
async fn edition(api: &Arc<Api>, reader: &Reader, offset: Option<i64>) -> Result<(Date, Option<Edition>), Stop> {
    let connection = reader.connection.clone();
    let now = now();
    let day = match offset.filter(|o| (-840..=840).contains(o)) {
        Some(minutes) => Date::at(now, i32::try_from(minutes * 60).unwrap_or(0)),
        None => editions::today(now),
    };
    let edition = api
        .db(move |store| store.write(|tx| editions::for_day(tx, &connection, day, now)))
        .await
        .ok();
    Ok((day, edition))
}

/// The library is down (`offlineHome`): the books the reader may still read here, with their places.
async fn offline_home(api: &Arc<Api>, reader: Reader) -> Result<Response, Stop> {
    let originals = api.prepare.dirs.originals();
    let home = api
        .db(move |store| {
            store.read(|db| {
                let now = now();
                if !readers::still_current(db, &reader.grant, &reader.connection, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mut readable = Vec::new();
                for (work, title) in offline::books(db, &reader.grant.id, now)? {
                    if offline::copy(db, &work, &originals)?.is_some() {
                        readable.push((work, title));
                    }
                }
                let ids: Vec<String> = readable.iter().map(|(w, _)| w.clone()).collect();
                let summaries = cinema::summaries(db, &reader.grant.id, &ids)?;
                let device = reader.device.is_some();
                let mut list = Vec::new();
                for (work, title) in &readable {
                    let cover = if device {
                        format!("display/covers/{work}")
                    } else {
                        format!("books/{work}/cover")
                    };
                    let mut book = Book::cinema(work, title, "", summaries.get(work), cover);
                    book.author =
                        query::book(db, &reader.connection, work)?.and_then(|b| b.author().map(str::to_owned));
                    list.push(book);
                }
                let leave_off = leave_off(db, &reader.grant.id)?;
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
                    notes: notebook::brief(db, &reader.grant.id, 24)?,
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

/// Books the reader finished or hid from Home.
fn leave_off(db: &Connection, principal: &str) -> rusqlite::Result<HashSet<String>> {
    let mut out: HashSet<String> = marks::marked(db, principal, "finished")?.into_iter().collect();
    out.extend(marks::marked(db, principal, "hidden")?);
    Ok(out)
}

fn device_name(db: &Connection, reader: &Reader) -> rusqlite::Result<Option<String>> {
    let Some(device) = &reader.device else {
        return Ok(None);
    };
    db.query_row("SELECT name FROM display_device WHERE id=?", [device], |r| r.get(0))
        .optional()
}

/// The reader's progress in Kavita's own reader, by book.
pub(super) type Progress = HashMap<String, KavitaProgress>;

pub(super) fn last_read(progress: &Progress, id: &str) -> i64 {
    kavita_time(progress.get(id).and_then(|p| p.last_read_at.as_deref()))
}

/// The book at Kavita's place in `summary`'s edition, as opening the book shows it.
fn at_kavita(
    db: &Connection,
    book: Book,
    summary: &Summary,
    progress: Option<&KavitaProgress>,
) -> wordperch_accounts::Result<Book> {
    let hrefs = position::section_hrefs(db, &summary.edition)?;
    let Some(place) = kavita_place(&hrefs, progress) else {
        return Ok(book);
    };
    let at = cinema::position(db, &summary.edition, Some(&place.href), 0)?;
    Ok(book.at(place.href, &at))
}

/// The books Home lists and the reader's places in them, before Home's own rows.
pub(super) struct Listed {
    books: Vec<Book>,
    summaries: HashMap<String, Summary>,
    pub(super) progress: Progress,
    /// The same progress in the order Kotlin's map keeps it.
    pub(super) ordered: Vec<(String, KavitaProgress)>,
    /// Books in progress here and in Kavita's reader, each with when it was last read.
    pub(super) started: Vec<(Book, i64)>,
    pub(super) kavita_only: Vec<(Book, i64)>,
}

/// Each listed series' books (`paired`), as Home's books.
fn listed(
    tx: &Connection,
    ask: &Ask,
    every: &[books::Book],
) -> wordperch_accounts::Result<(Vec<Book>, HashMap<String, Summary>)> {
    let (by_id, by_series) = books::index(every);
    let (connection, libraries) = (&ask.reader.connection, ask.library_ids());
    let mut paired: Vec<(String, &Series)> = Vec::new();
    for row in &ask.rows {
        let first = match wordperch_library::copies::first_of(tx, connection, &row.id)? {
            Some(copy) => copy.work,
            None => wordperch_library::copies::find_or_create(tx, connection, &row.id, "0", now(), || Ok(None))?.work,
        };
        let all: Vec<String> = by_series
            .get(query::qualify(&row.id).as_str())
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
    let summaries = cinema::summaries(tx, &ask.reader.grant.id, &ids)?;
    let mut list = Vec::with_capacity(paired.len());
    for (id, row) in &paired {
        // Each book under its own title, not the series'; before the reader's catalogue is in, as the catalogue
        // knows it already, if it does.
        let known = match by_id.get(id.as_str()) {
            Some(b) => Some(b.title.clone()),
            None if !ask.source.ready() => query::book(tx, connection, id)?.map(|b| b.title),
            None => None,
        };
        let title = known
            .filter(|t| !kotlin::is_blank(t))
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

/// The books in progress, here and in Kavita's own reader.
fn in_progress(tx: &Connection, ask: &Ask, every: &[books::Book]) -> wordperch_accounts::Result<Listed> {
    let (list, summaries) = listed(tx, ask, every)?;
    let principal = &ask.reader.grant.id;
    // Kavita's own reader counts once the catalogue is in, and not for a search.
    let ordered = if ask.source == Source::Catalogue {
        books::kavita_progress(tx, principal, &ask.reader.connection)?
    } else {
        Vec::new()
    };
    let progress: Progress = ordered.iter().cloned().collect();
    let mut started = Vec::new();
    for book in list.iter().filter(|b| started_book(&summaries, b)) {
        let s = &summaries[&book.id];
        let kept = progress.get(&book.id);
        // Where a book was read last in Kavita's own reader, Home shows that place, as opening the book does.
        let newer = kept.filter(|p| p.pages > 0 && last_read(&progress, &book.id) > s.saved_at);
        let shown = match newer {
            Some(p) => at_kavita(tx, book.clone(), s, Some(p))?,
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
        kotlin::compare(&at(&b.1), &at(&a.1))
    });
    let mut kavita_only = Vec::new();
    for (id, p) in elsewhere {
        let Some(b) = query::book(tx, &ask.reader.connection, id)?.filter(|b| ask.view.allows(b)) else {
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
        // With a prepared copy, Kavita's page names the chapter and the time left.
        if let Some(s) = summary {
            book = at_kavita(tx, book, s, progress.get(&b.id))?;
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

/// Home's whole reply, in one transaction as Kotlin's.
fn assemble(tx: &Connection, state: &State, ask: &Ask) -> wordperch_accounts::Result<Home> {
    let principal = &ask.reader.grant.id;
    let now = now();
    if !readers::still_current(tx, &ask.reader.grant, &ask.reader.connection, now)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let every = if ask.source.ready() {
        super::curated::every(state, tx, ask.keeps)?
    } else {
        Arc::default()
    };
    let listed = in_progress(tx, ask, &every)?;
    let leave_off = leave_off(tx, principal)?;
    // Home's curated rows need the catalogue, and a search has none.
    let curated = if ask.source == Source::Catalogue {
        super::curated::rows(state, tx, ask, &listed, &every, now)?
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
        borrowed(tx, ask, now)?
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
    let up_next = up_next(tx, ask, &listed, &reading)?;
    let hidden: HashSet<String> = if ask.source.searching() {
        HashSet::new()
    } else {
        marks::marked(tx, principal, "hidden")?.into_iter().collect()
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
        Some(book) => catch_up(tx, principal, book)?,
        None => Vec::new(),
    };
    catch_up.extend(cards_due(tx, principal, now)?);
    let rows = shelves(
        tx,
        ask,
        &listed,
        &curated,
        borrowed.into_iter().map(|(b, _)| b).collect(),
    )?;
    let passage = passage(tx, &listed.summaries, featured.as_ref())?;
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
        notes: notebook::brief(tx, principal, 24)?,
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

/// The flashcards due now, as one card.
fn cards_due(tx: &Connection, principal: &str, now: i64) -> wordperch_accounts::Result<Option<CatchUp>> {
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

/// Books another reader lent this one (#100), soonest due first, each with when it was last read when started.
fn borrowed(tx: &Connection, ask: &Ask, now: i64) -> wordperch_accounts::Result<Vec<(Book, Option<i64>)>> {
    let principal = &ask.reader.grant.id;
    let lent = wordperch_library::loans::borrowed(tx, principal, now)?;
    let ids: Vec<String> = lent.iter().map(|l| l.book.clone()).collect();
    let summaries = cinema::summaries(tx, principal, &ids)?;
    let mut out = Vec::new();
    for loan in lent {
        let Some(b) = query::book(tx, &ask.reader.connection, &loan.book)? else {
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
            lender: wordperch_library::loans::reader_name(tx, &loan.lender)?,
            due_at: loan.due_at,
            can_renew: !loan.renewed,
        });
        let at = started(&summaries, &book).then(|| summaries.get(&book.id).map_or(0, |s| s.saved_at));
        out.push((book, at));
    }
    Ok(out)
}

/// Up next: the books the reader queued, newest first, that they haven't started.
fn up_next(tx: &Connection, ask: &Ask, listed: &Listed, reading: &[Book]) -> wordperch_accounts::Result<Vec<Book>> {
    let mut out = Vec::new();
    let queued = marks::marked(tx, &ask.reader.grant.id, "next")?;
    for id in queued.iter().filter(|id| reading.iter().all(|b| b.id != **id)).take(12) {
        if let Some(book) = listed.books.iter().find(|b| b.id == *id) {
            out.push(book.clone());
        } else if let Some(b) = query::book(tx, &ask.reader.connection, id)? {
            let library = ask.library(&b.library_id).unwrap_or_default();
            let mut book = Book::cinema(&b.id, &b.title, library, listed.summaries.get(&b.id), ask.cover(&b.id));
            book.author = b.author().map(str::to_owned);
            out.push(book);
        }
    }
    Ok(out)
}

/// The sentence where the reader stopped in the featured book.
fn passage(
    tx: &Connection,
    summaries: &HashMap<String, Summary>,
    featured: Option<&Book>,
) -> wordperch_accounts::Result<Option<Passage>> {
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
    Ok(cinema::passage_at(tx, &s.edition, href, s.offset)?.map(|text| Passage {
        text,
        chapter: s.position.chapter,
    }))
}

/// `catchUpFor(loadBookDetail(...))`: the recap, cast and quiz the reader may see so far, then their newest notes.
fn catch_up(tx: &Connection, principal: &str, book: &Book) -> wordperch_accounts::Result<Vec<CatchUp>> {
    let Some(edition) = &book.edition_id else {
        return Ok(Vec::new());
    };
    let fields = enrichments::read(tx, principal, edition, false)?.fields;
    let mut cards = Vec::new();
    for (kind, title) in [("recap", "Recap"), ("cast", "Who's who"), ("quiz", "Quick quiz")] {
        let has = |key: &str, part: &str| key.to_lowercase().contains(part);
        let Some(item) = fields
            .iter()
            .find(|f| has(&f.field_key, kind) || (kind == "cast" && has(&f.field_key, "character")))
        else {
            continue;
        };
        cards.push(CatchUp {
            kind,
            title: title.into(),
            body: cinema::clip(&item.value_text, 160),
        });
    }
    // The edition's study notes, newest first, then the reader's own on the book: the first gives the line.
    let study: Vec<String> = tx
        .prepare(
            "
            SELECT content
            FROM saved_study_note
            WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC
            LIMIT 24
        ",
        )?
        .query_map([principal, edition.as_str()], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    let own = notes::for_book(tx, principal, &book.id)?;
    let count = study.len() + own.len();
    let line = if let Some(content) = study.first() {
        let raw = kotlin::trim(content);
        let body = kotlin::take(raw, 480);
        Some(last_line(&body).unwrap_or_else(|| study_title(raw)))
    } else {
        own.first()
            .map(|n| last_line(&n.body).unwrap_or_else(|| n.quote.clone()))
    };
    if let Some(line) = line {
        let title = if count == 1 {
            "1 note".to_owned()
        } else {
            format!("{count} notes")
        };
        cards.push(CatchUp {
            kind: "notes",
            title,
            body: cinema::clip(&line, 160),
        });
    }
    Ok(cards)
}

fn last_line(body: &str) -> Option<String> {
    kotlin::lines(body)
        .into_iter()
        .rev()
        .find(|l| !kotlin::is_blank(l))
        .map(str::to_owned)
}

/// A study note's title: its first line without a heading's `#`, else "Study note", cut to 80.
fn study_title(body: &str) -> String {
    let first = kotlin::lines(body).first().map_or("", |l| kotlin::trim(l));
    let first = kotlin::trim(first.strip_prefix('#').unwrap_or(first));
    kotlin::take(if first.is_empty() { "Study note" } else { first }, 80).into_owned()
}

/// The Borrowed row, then each curated row with its books as Home shows them.
fn shelves(
    tx: &Connection,
    ask: &Ask,
    listed: &Listed,
    curated: &[(wordperch_library::home::shelves::Row, Vec<books::Book>)],
    borrowed: Vec<Book>,
) -> wordperch_accounts::Result<Vec<Shelf>> {
    let mut out = Vec::new();
    if !borrowed.is_empty() {
        let mut lenders: Vec<&str> = Vec::new();
        for lender in borrowed
            .iter()
            .filter_map(|b| b.loan.as_ref().map(|l| l.lender.as_str()))
        {
            if !lenders.contains(&lender) {
                lenders.push(lender);
            }
        }
        let why = match (borrowed.as_slice(), lenders.as_slice()) {
            ([one], [lender]) => {
                let due = one.loan.as_ref().map_or(0, |l| l.due_at);
                let day = Date::at(due, wordperch_domain::java::system_offset(due));
                format!("From {lender} until {}", day.short_month_day())
            }
            (_, [lender]) => format!("From {lender}, each for 21 days"),
            _ => "Lent to you by readers here, each for 21 days".to_owned(),
        };
        out.push(Shelf {
            id: "borrowed",
            title: "Borrowed".into(),
            why: Some(why),
            theme: None,
            accent: None,
            lead: false,
            books: borrowed,
        });
    }
    let missing: Vec<String> = curated
        .iter()
        .flat_map(|(row, _)| row.books.iter())
        .filter(|id| !listed.summaries.contains_key(*id))
        .cloned()
        .collect();
    let shelf_summaries = cinema::summaries(tx, &ask.reader.grant.id, &missing)?;
    for (row, picked) in curated {
        let books = picked
            .iter()
            .map(|b| {
                let mut book = listed
                    .started
                    .iter()
                    .chain(&listed.kavita_only)
                    .find(|(s, _)| s.id == b.id)
                    .map_or_else(
                        || {
                            let summary = listed.summaries.get(&b.id).or_else(|| shelf_summaries.get(&b.id));
                            let library = ask.library(&b.library_id).unwrap_or_default();
                            let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
                            book.author = b.author().map(str::to_owned);
                            book
                        },
                        |(s, _)| s.clone(),
                    );
                if let Some((_, note)) = row.notes.iter().find(|(id, _)| *id == book.id) {
                    book.note = Some(note.clone());
                }
                book
            })
            .collect();
        out.push(Shelf {
            id: row.id,
            title: row.title.clone(),
            why: Some(row.why.clone()),
            theme: row.theme.clone(),
            accent: row.accent.clone(),
            lead: row.lead,
            books,
        });
    }
    Ok(out)
}
