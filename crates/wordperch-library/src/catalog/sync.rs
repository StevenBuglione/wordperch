//! What a catalogue sync writes (Kotlin `Catalog.syncNow` and `storeBooks`), statement by statement and in Kotlin's
//! order. The caller runs each step in its own transaction, as Kotlin does, and talks to the library between them.
//!
//! A failure is [`Error::Failure`] with the reason Kotlin records in `catalog_sync.failure`: a library contract code
//! such as `upstream_contract`, or the name of the exception Kotlin would have thrown.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_library_protocol::{BookListing, SeriesListing};

use super::text::{self, FORMAT, WHOLE_SERIES};
use crate::copies::{self, Copy};
use crate::{events, matching};

/// `Catalog.fillIsbn13`, run once at start for the library readers sign in to: entries of `connection` stored
/// before #187 get their checked ISBN-13, so new copies can match them. An ISBN that isn't one stays without.
/// Returns how many entries were filled.
pub fn fill_isbn13(db: &Connection, connection: &str) -> rusqlite::Result<usize> {
    let found: Vec<(i64, String)> = {
        let mut query = db.prepare(
            "SELECT rowid, isbn FROM catalog_book WHERE isbn13 IS NULL AND isbn IS NOT NULL AND connection_id=?",
        )?;
        let rows = query.query_map([connection], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        rows.filter_map(|row| {
            row.map(|(id, isbn)| matching::isbn13(Some(&isbn)).map(|isbn| (id, isbn)))
                .transpose()
        })
        .collect::<rusqlite::Result<_>>()?
    };
    let mut update = db.prepare("UPDATE catalog_book SET isbn13=? WHERE rowid=?")?;
    for (row, isbn) in &found {
        update.execute(params![isbn, row])?;
    }
    Ok(found.len())
}

/// A reader's last sync of a library (`SyncState`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncState {
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub series_total: i64,
    pub series_done: i64,
    pub failure: Option<String>,
}

impl SyncState {
    /// A sync is under way: none has finished, or one started after the last finished.
    pub fn running(&self) -> bool {
        self.failure.is_none() && self.finished_at.is_none_or(|f| self.started_at > f)
    }
}

/// `Catalog.syncState`.
pub fn state(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<SyncState>> {
    db.query_row(
        "SELECT started_at, finished_at, series_total, series_done, failure FROM catalog_sync WHERE principal_id=? AND connection_id=?",
        params![principal, connection],
        |r| {
            Ok(SyncState {
                started_at: r.get(0)?,
                finished_at: r.get(1)?,
                series_total: r.get(2)?,
                series_done: r.get(3)?,
                failure: r.get(4)?,
            })
        },
    )
    .optional()
}

/// Whether the reader's catalogue is ready: a sync finished with some series (`Catalog.ready`).
pub fn ready(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<bool> {
    Ok(state(db, principal, connection)?.is_some_and(|s| s.finished_at.is_some() && s.series_total > 0))
}

/// Whether any series was read in an older way than [`FORMAT`] (`Catalog.outdated`).
pub fn outdated(db: &Connection, connection: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM catalog_series WHERE connection_id=? AND detail_changed_at IS NOT NULL AND detail_changed_at NOT LIKE ? LIMIT 1",
            params![connection, format!("{FORMAT}:%")],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// The sync starts: a new row, or the last one restarted with nothing done and no failure.
pub fn begin(db: &Connection, principal: &str, connection: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO catalog_sync(principal_id, connection_id, started_at, finished_at, series_total, series_done, failure)
         VALUES(?,?,?,NULL,0,0,NULL)
         ON CONFLICT(principal_id, connection_id) DO UPDATE SET started_at=excluded.started_at,
             series_done=0, failure=NULL",
        params![principal, connection, now],
    )?;
    Ok(())
}

/// Records why a sync stopped; the last finished sync, if any, keeps answering (`Catalog.stopped`).
pub fn stopped(db: &Connection, principal: &str, connection: &str, reason: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_sync SET failure=? WHERE principal_id=? AND connection_id=? AND (finished_at IS NULL OR started_at > finished_at)",
        params![reason, principal, connection],
    )?;
    Ok(())
}

fn contract(id: &str) -> Result<String> {
    text::upstream_id(id)
        .map(str::to_owned)
        .ok_or(Error::Failure("upstream_contract"))
}

/// A series' name as the catalogue keeps it.
fn series_name(raw: &str) -> String {
    let title = text::reader_title(kotlin::trim(raw));
    if kotlin::is_blank(&title) {
        raw.to_owned()
    } else {
        title
    }
}

/// Stores every listed series, with the reader's progress in each, and returns the ones whose books must be read
/// again: new, changed, read in an older way, or (with several books) read further since.
pub fn store_listed(
    db: &Connection,
    principal: &str,
    connection: &str,
    listed: &[SeriesListing],
    generation: i64,
) -> Result<Vec<String>> {
    let mut previous: HashMap<String, (Option<String>, i64)> = HashMap::new();
    let mut query = db.prepare(
        "SELECT upstream_id, detail_changed_at, changed_at, book_count FROM catalog_series WHERE connection_id=?",
    )?;
    for row in query.query_map([connection], |r| {
        Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, Option<i64>>(3)?))
    })? {
        let (id, detail, books) = row?;
        // `getInt` reads NULL as 0.
        previous.insert(id, (detail, books.unwrap_or(0)));
    }
    let mut old_progress: HashMap<String, i64> = HashMap::new();
    let mut query = db.prepare(
        "SELECT upstream_series, pages_read FROM catalog_progress WHERE principal_id=? AND connection_id=? AND upstream_chapter='0'",
    )?;
    for row in query.query_map(params![principal, connection], |r| {
        Ok((r.get::<_, String>(0)?, r.get(1)?))
    })? {
        let (id, pages) = row?;
        old_progress.insert(id, pages);
    }
    let mut ids = Vec::with_capacity(listed.len());
    let mut upsert = db.prepare(
        "INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, word_count, seen)
         VALUES(?,?,?,?,?,?,?,?,?)
         ON CONFLICT(connection_id, upstream_id) DO UPDATE SET library_id=excluded.library_id, name=excluded.name,
             sort_name=excluded.sort_name, added_at=excluded.added_at, changed_at=excluded.changed_at,
             word_count=excluded.word_count, seen=excluded.seen",
    )?;
    for row in listed {
        let id = contract(&row.id)?;
        let name = series_name(&row.name);
        let sort_source = row
            .sort_name
            .as_deref()
            .filter(|s| !kotlin::is_blank(s))
            .unwrap_or(&name);
        let sort = text::sort_key(&text::reader_title(sort_source));
        upsert.execute(params![
            connection,
            id,
            contract(&row.section)?,
            name,
            sort,
            row.created_at,
            row.revision,
            row.word_count,
            generation
        ])?;
        ids.push(id);
    }
    let mut progress = db.prepare(
        "INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
         VALUES(?,?,?,'0',?,?)
         ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
             pages_read=excluded.pages_read, last_read_at=excluded.last_read_at",
    )?;
    let mut stale = Vec::new();
    for (row, id) in listed.iter().zip(&ids) {
        progress.execute(params![
            principal,
            connection,
            id,
            row.pages_read,
            row.last_read_at.as_deref().filter(|_| row.pages_read > 0)
        ])?;
        let before = previous.get(id);
        // A series with several books is read again when its reading moved, for each book's own progress.
        let moved = before.is_some_and(|b| b.1 > 1) && old_progress.get(id) != Some(&i64::from(row.pages_read));
        let current = format!("{FORMAT}:{}", row.revision);
        if before.is_none_or(|b| b.0.as_deref() != Some(current.as_str())) || moved {
            stale.push(id.clone());
        }
    }
    Ok(stale)
}

/// How many series were listed, and how many of them needed nothing read.
pub fn totals(db: &Connection, principal: &str, connection: &str, total: usize, done: usize) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_sync SET series_total=?, series_done=? WHERE principal_id=? AND connection_id=?",
        params![count(total), count(done), principal, connection],
    )?;
    Ok(())
}

/// How many series are done so far.
pub fn done(db: &Connection, principal: &str, connection: &str, done: usize) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_sync SET series_done=? WHERE principal_id=? AND connection_id=?",
        params![count(done), principal, connection],
    )?;
    Ok(())
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// The end: series this reader no longer sees are gone, unless an age limit could hide them, and the sync is done.
pub fn finish(
    db: &Connection,
    principal: &str,
    connection: &str,
    generation: i64,
    restricted: bool,
    libraries: &[String],
    now: i64,
) -> rusqlite::Result<()> {
    if !restricted && !libraries.is_empty() {
        db.execute(
            &format!(
                "DELETE FROM catalog_series WHERE connection_id=? AND seen<? AND library_id IN ({})
                 AND NOT EXISTS (SELECT 1 FROM catalog_sync s WHERE s.connection_id=catalog_series.connection_id AND s.principal_id<>? AND (s.finished_at IS NULL OR s.started_at > s.finished_at))",
                sql_list(libraries)
            ),
            params![connection, generation, principal],
        )?;
    }
    db.execute(
        "UPDATE catalog_sync SET finished_at=?, series_done=series_total WHERE principal_id=? AND connection_id=?",
        params![now, principal, connection],
    )?;
    Ok(())
}

/// IDs as an SQL list of text literals (`sqlList`).
pub fn sql_list(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",")
}

/// A writer worth naming: one whose name has a letter, by their ID; each writer once, in the book's order.
fn writers(book: &BookListing) -> Result<Vec<(String, String)>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for person in &book.writers {
        let Some(name) = person.name.as_deref().map(kotlin::trim).filter(|n| text::has_letter(n)) else {
            continue;
        };
        let id = contract(&person.id)?;
        if seen.insert(id.clone()) {
            out.push((id, name.to_owned()));
        }
    }
    Ok(out)
}

/// The book's title: the series' for its only book, else its own, else the series' with its number or place.
fn title(book: &BookListing, series: &str, single: bool, index: usize) -> String {
    if single {
        return series.to_owned();
    }
    let own = [&book.title_name, &book.volume_name, &book.title]
        .into_iter()
        .find_map(|t| t.as_deref().and_then(text::own_title));
    if let Some(own) = own {
        return text::series_suffix_free(&text::reader_title(own), series);
    }
    match book.number {
        Some(n) => format!("{series} {}", text::format_number(n)),
        None => format!("{series} {}", index + 1),
    }
}

/// `distinctBy { it.lowercase() }.take(limit)` of the names worth showing, as JSON.
fn names_json(raw: &[String], limit: usize) -> String {
    let mut seen = HashSet::new();
    let names: Vec<String> = raw
        .iter()
        .filter_map(|g| text::genre_name(g))
        .filter(|g| seen.insert(g.to_lowercase()))
        .take(limit)
        .collect();
    serde_json::Value::from(names).to_string()
}

/// `releaseDate?.take(4)?.toIntOrNull()?.takeIf { it in 2..9999 }`: Kotlin reads digits of any script.
fn release_year(date: Option<&str>) -> Option<i64> {
    let head = kotlin::take(date?, 4);
    let (negative, digits) = match head.strip_prefix(['+', '-']) {
        Some(rest) => (head.starts_with('-'), rest),
        None => (false, head.as_ref()),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for c in digits.chars() {
        // Half a surrogate pair is no digit to Kotlin.
        if c.len_utf16() > 1 {
            return None;
        }
        value = value * 10 + digit(c)?;
    }
    let value = if negative { -value } else { value };
    (2..=9999).contains(&value).then_some(value)
}

/// `Character.digit(c, 10)`: a decimal digit of any script, by its place in its run of ten.
fn digit(c: char) -> Option<i64> {
    use unicode_general_category::{GeneralCategory, get_general_category};
    let decimal = |c: char| get_general_category(c) == GeneralCategory::DecimalNumber;
    if !decimal(c) {
        return None;
    }
    let mut start = u32::from(c);
    while start > 0 && char::from_u32(start - 1).is_some_and(decimal) {
        start -= 1;
    }
    Some(i64::from((u32::from(c) - start) % 10))
}

fn blank_to_none(value: Option<&str>) -> Option<&str> {
    value.map(kotlin::trim).filter(|v| !kotlin::is_blank(v))
}

/// The work a new copy with ISBN-13 `isbn` belongs to: the only work in the catalogue with it, when this library
/// holds no copy of it (`identifiedWork`).
fn identified_work(db: &Connection, connection: &str, isbn: &str) -> rusqlite::Result<Option<String>> {
    let works: Vec<String> = db
        .prepare("SELECT DISTINCT book_id FROM catalog_book WHERE isbn13=? LIMIT 2")?
        .query_map([isbn], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let [work] = works.as_slice() else { return Ok(None) };
    let here = db
        .query_row(
            "SELECT 1 FROM library_copy WHERE work_id=? AND connection_id=? LIMIT 1",
            params![work, connection],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    Ok((!here).then(|| work.clone()))
}

/// What a series' books are stored with.
struct Series<'a> {
    principal: &'a str,
    connection: &'a str,
    id: String,
    name: String,
    created_at: &'a str,
    now: i64,
}

/// This library's copy of each book in a series, and through it the book's work (`bookIds`).
fn book_ids(
    db: &Connection,
    series: &Series<'_>,
    chapters: &[String],
    single: bool,
    isbns: &HashMap<String, Option<String>>,
) -> Result<Vec<(String, Copy)>> {
    let (connection, id, now) = (series.connection, series.id.as_str(), series.now);
    let identified = |book: &str| -> rusqlite::Result<Option<String>> {
        match isbns.get(book).and_then(Option::as_deref) {
            Some(isbn) => identified_work(db, connection, isbn),
            None => Ok(None),
        }
    };
    let create =
        |chapter: &str, book: &str| copies::find_or_create(db, connection, id, chapter, now, || identified(book));
    // A copy listed live before the catalogue read it joins the identified work the first time the catalogue lists it.
    let adopt = |copy: Copy, book: &str| -> Result<Copy> {
        let listed = db
            .query_row(
                "SELECT 1 FROM catalog_book WHERE book_id=? LIMIT 1",
                [&copy.work],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if listed {
            return Ok(copy);
        }
        let Some(joined) = identified(book)?.filter(|j| *j != copy.work) else {
            return Ok(copy);
        };
        Ok(if copies::join(db, &copy, &joined, now)? {
            Copy { work: joined, ..copy }
        } else {
            copy
        })
    };
    if single {
        let only = &chapters[0];
        return Ok(vec![(only.clone(), adopt(create(WHOLE_SERIES, only)?, only)?)]);
    }
    if let Some(whole) = copies::at(db, connection, id, WHOLE_SERIES)? {
        // Which book the series' only-book copy stood for: the one the catalogue had, or before the catalogue, the first.
        let was: Option<String> = db
            .query_row(
                "SELECT c.upstream_chapter FROM catalog_book c WHERE c.copy_id=?",
                [&whole.id],
                |r| r.get(0),
            )
            .optional()?;
        let target = match was.as_deref() {
            Some(w) if w != WHOLE_SERIES && chapters.iter().any(|c| c == w) => Some(w.to_owned()),
            None | Some(WHOLE_SERIES) => Some(
                chapters
                    .first()
                    .ok_or(Error::Failure("NoSuchElementException"))?
                    .clone(),
            ),
            Some(_) => None,
        };
        if let Some(target) = target
            && copies::at(db, connection, id, &target)?.is_none()
        {
            copies::move_to(db, &whole.id, &target)?;
            if was.is_none() {
                adopt(whole, &target)?;
            }
        }
    }
    chapters.iter().map(|c| Ok((c.clone(), create(c, c)?))).collect()
}

/// Stores a series' books in place of what the catalogue had, with their copies, writers and the reader's progress
/// in each; raises `book.added` for works no library listed before (except on a library's first sync) and sums the
/// series up (`storeBooks`).
pub fn store_books(
    db: &Connection,
    principal: &str,
    connection: &str,
    listing: &SeriesListing,
    books: &[BookListing],
    now: i64,
) -> Result<()> {
    let series = Series {
        principal,
        connection,
        id: contract(&listing.id)?,
        name: series_name(&listing.name),
        created_at: &listing.created_at,
        now,
    };
    let single = books.len() == 1;
    let chapters: Vec<String> = books.iter().map(|b| contract(&b.id)).collect::<Result<_>>()?;
    let isbns: HashMap<String, Option<String>> = chapters
        .iter()
        .zip(books)
        .map(|(c, b)| (c.clone(), matching::isbn13(b.isbn.as_deref())))
        .collect();
    let ids = book_ids(db, &series, &chapters, single, &isbns)?;
    let works = distinct(ids.iter().map(|(_, copy)| copy.work.clone()));
    let mut known = HashSet::new();
    for work in &works {
        if db
            .query_row("SELECT 1 FROM catalog_book WHERE book_id=? LIMIT 1", [work], |_| Ok(()))
            .optional()?
            .is_some()
        {
            known.insert(work.clone());
        }
    }
    let first_sync: bool = db.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM catalog_sync WHERE connection_id=? AND finished_at IS NOT NULL)",
        [connection],
        |r| r.get(0),
    )?;
    db.execute(
        "DELETE FROM catalog_book WHERE connection_id=? AND upstream_series=?",
        params![connection, series.id],
    )?;
    let by_chapter: HashMap<&str, &Copy> = ids.iter().map(|(c, copy)| (c.as_str(), copy)).collect();
    insert_books(db, &series, books, &chapters, single, &by_chapter, &isbns)?;
    if !first_sync {
        for work in works.iter().filter(|w| !known.contains(*w)) {
            events::emit_to_all(db, events::BOOK_ADDED, work, work, now)?;
        }
    }
    if !single {
        store_progress(db, &series, books, &chapters)?;
    }
    sum_up(db, &series, books, &chapters, &by_chapter)
}

fn distinct(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    items.filter(|i| seen.insert(i.clone())).collect()
}

/// Every book, then every writer, as Kotlin's two batches run.
fn insert_books(
    db: &Connection,
    series: &Series<'_>,
    books: &[BookListing],
    chapters: &[String],
    single: bool,
    ids: &HashMap<&str, &Copy>,
    isbns: &HashMap<String, Option<String>>,
) -> Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, position, number, title, sort_title,
             summary, genres, release_year, language, isbn, word_count, pages, age_rating, readable, added_at, copy_id, tags, format, isbn13)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    let mut people = Vec::new();
    for (index, (book, chapter)) in books.iter().zip(chapters).enumerate() {
        let copy = ids
            .get(chapter.as_str())
            .ok_or(Error::Failure("NoSuchElementException"))?;
        let title = title(book, &series.name, single, index);
        let key = if single { WHOLE_SERIES } else { chapter.as_str() };
        insert.execute(rusqlite::params_from_iter::<[&dyn rusqlite::ToSql; 22]>([
            &series.connection,
            &series.id,
            &key,
            &copy.work,
            &count(index),
            &book.number,
            &title,
            &text::sort_key(&title),
            &book.summary.as_deref().and_then(text::summary),
            &names_json(&book.genres, 6),
            &release_year(book.release_date.as_deref()),
            &blank_to_none(book.language.as_deref()),
            &blank_to_none(book.isbn.as_deref()),
            &book.word_count,
            &book.pages,
            &book.age_rating,
            &i64::from(text::readable(&book.formats)),
            &book.created_at.as_deref().unwrap_or(series.created_at),
            &copy.id,
            &names_json(&book.tags, 12),
            &text::format_of(&book.formats),
            &isbns.get(chapter).cloned().flatten(),
        ]))?;
        for (at, (person, name)) in writers(book)?.into_iter().enumerate() {
            people.push((key, person, name, at));
        }
    }
    let mut writer = db.prepare("INSERT OR IGNORE INTO catalog_writer VALUES(?,?,?,?,?,?)")?;
    for (key, person, name, at) in people {
        writer.execute(params![series.connection, series.id, key, person, name, count(at)])?;
    }
    Ok(())
}

/// The reader's progress in each book of a series with several.
fn store_progress(db: &Connection, series: &Series<'_>, books: &[BookListing], chapters: &[String]) -> Result<()> {
    let mut progress = db.prepare(
        "INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
         VALUES(?,?,?,?,?,?)
         ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
             pages_read=excluded.pages_read, last_read_at=excluded.last_read_at",
    )?;
    for (book, chapter) in books.iter().zip(chapters) {
        progress.execute(params![
            series.principal,
            series.connection,
            series.id,
            chapter,
            book.pages_read,
            book.last_read_at.as_deref().filter(|_| book.pages_read > 0)
        ])?;
    }
    Ok(())
}

/// The series' count, format mark, first book and author: the writer of most of its books, earliest named first on
/// a tie.
fn sum_up(
    db: &Connection,
    series: &Series<'_>,
    books: &[BookListing],
    chapters: &[String],
    ids: &HashMap<&str, &Copy>,
) -> Result<()> {
    // Per writer, in first-seen order: their name, how many books name them, and the earliest place they're named.
    let mut tally: Vec<(String, String, usize, usize)> = Vec::new();
    for book in books {
        for (at, (person, name)) in writers(book)?.into_iter().enumerate() {
            match tally.iter_mut().find(|t| t.0 == person) {
                Some(t) => {
                    t.2 += 1;
                    t.3 = t.3.min(at);
                }
                None => tally.push((person, name, 1, at)),
            }
        }
    }
    let mut ranked: Vec<&(String, String, usize, usize)> = tally.iter().collect();
    ranked.sort_by(|a, b| b.2.cmp(&a.2).then(a.3.cmp(&b.3)));
    let author = ranked.first().map(|t| t.1.clone());
    let first = chapters
        .first()
        .and_then(|c| ids.get(c.as_str()))
        .map(|c| c.work.clone());
    db.execute(
        "UPDATE catalog_series SET book_count=?, detail_changed_at=? || ':' || changed_at, first_book=?, author=? WHERE connection_id=? AND upstream_id=?",
        params![count(books.len()), FORMAT, first, author, series.connection, series.id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_years_read_any_script() {
        assert_eq!(release_year(Some("1999-01-01")), Some(1999));
        assert_eq!(release_year(Some("+199")), Some(199));
        assert_eq!(release_year(Some("٢٠٢٠")), Some(2020));
        assert_eq!(release_year(Some("0001")), None);
        assert_eq!(release_year(Some("19x9")), None);
        assert_eq!(release_year(None), None);
    }

    #[test]
    fn titles_fall_back_to_the_series() {
        let mut book = BookListing {
            id: "1".into(),
            number: Some(2.0),
            volume_name: Some("Vol. 2".into()),
            title: None,
            title_name: None,
            range: None,
            special: false,
            pages: 0,
            pages_read: 0,
            last_read_at: None,
            summary: None,
            writers: vec![],
            genres: vec![],
            age_rating: 0,
            release_date: None,
            language: None,
            isbn: None,
            word_count: 0,
            formats: vec![],
            created_at: None,
            tags: vec![],
        };
        assert_eq!(title(&book, "Dune", false, 0), "Dune 2");
        assert_eq!(title(&book, "Dune", true, 0), "Dune");
        book.number = None;
        assert_eq!(title(&book, "Dune", false, 4), "Dune 5");
        book.title_name = Some(" Children of Dune (Dune, Book 3) ".into());
        assert_eq!(title(&book, "Dune", false, 4), "Children of Dune");
    }
}
