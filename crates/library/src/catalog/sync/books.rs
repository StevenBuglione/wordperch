use std::collections::{HashMap, HashSet};
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::utf16;
use wordperch_library_provider_api::{BookListing, SeriesListing};
use wordperch_store::{Error, Result};

use super::{contract, count, series_name};
use crate::catalog::text::{self, FORMAT, WHOLE_SERIES};
use crate::copies::{self, Copy};
use crate::{events, matching, own_details};

fn writers(book: &BookListing) -> Result<Vec<(String, String)>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for person in &book.writers {
        let Some(name) = person.name.as_deref().map(utf16::trim).filter(|n| text::has_letter(n)) else {
            continue;
        };
        let id = contract(&person.id)?;
        if seen.insert(id.clone()) {
            out.push((id, name.to_owned()));
        }
    }
    Ok(out)
}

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

pub(crate) fn release_year(date: Option<&str>) -> Option<i64> {
    let head = utf16::take(date?, 4);
    let (negative, digits) = match head.strip_prefix(['+', '-']) {
        Some(rest) => (head.starts_with('-'), rest),
        None => (false, head.as_ref()),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for c in digits.chars() {
        if c.len_utf16() > 1 {
            return None;
        }
        value = value * 10 + digit(c)?;
    }
    let value = if negative { -value } else { value };
    (2..=9999).contains(&value).then_some(value)
}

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
    value.map(utf16::trim).filter(|v| !utf16::is_blank(v))
}

#[derive(Clone, Copy)]
struct Told<'a> {
    isbn: &'a str,
    recorded: bool,
}

struct Identified(HashMap<String, (String, bool)>);

impl Identified {
    fn none() -> Self {
        Self(HashMap::new())
    }

    fn work(&self, db: &Connection, connection: &str, book: &str) -> rusqlite::Result<Option<String>> {
        let Some((isbn, recorded)) = self.0.get(book) else {
            return Ok(None);
        };
        let told = Told {
            isbn,
            recorded: *recorded,
        };
        identified_work(db, connection, told)
    }
}

fn identified_work(db: &Connection, connection: &str, told: Told<'_>) -> rusqlite::Result<Option<String>> {
    let works: Vec<String> = db
        .prepare_cached(
            "SELECT DISTINCT b.book_id FROM catalog_book b LEFT JOIN catalog_series s
                ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
             WHERE b.isbn13=? AND NOT (b.connection_id='native-folders'
                AND s.library_id IN (SELECT connection_id FROM library_member WHERE provider='added-private')) LIMIT 2",
        )?
        .query_map([told.isbn], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let [work] = works.as_slice() else { return Ok(None) };
    let here = db
        .query_row_cached(
            "SELECT 1 FROM library_copy c LEFT JOIN catalog_book b ON b.copy_id=c.id
             WHERE c.work_id=? AND c.connection_id=? AND COALESCE(b.recorded,0)=? LIMIT 1",
            params![work, connection, told.recorded],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    Ok((!here).then(|| work.clone()))
}

struct Series<'a> {
    principal: &'a str,
    connection: &'a str,
    id: String,
    name: String,
    created_at: &'a str,
    single: bool,
    now: i64,
}

fn native_ids(
    db: &Connection,
    series: &Series<'_>,
    chapters: &[String],
    known: &Identified,
) -> Result<Vec<(String, Copy)>> {
    let source = series.connection;
    let id = &series.id;
    let previous = copies::at(db, source, id, WHOLE_SERIES)?;
    if let (Some(copy), [only]) = (previous, chapters) {
        copies::move_to(db, &copy.id, only)?;
    }
    let mut rows = Vec::with_capacity(chapters.len());
    for chapter in chapters {
        let moved: Option<String> = db
            .query_row_cached(
                "SELECT id FROM library_copy WHERE connection_id=? AND upstream_chapter=? AND upstream_series<>?",
                params![source, chapter, id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(copy) = moved {
            db.execute("DELETE FROM catalog_book WHERE copy_id=?", [&copy])?;
            db.execute(
                "UPDATE library_copy SET upstream_series=? WHERE id=?",
                params![id, copy],
            )?;
        }
        let copy = copies::find_or_create(db, source, id, chapter, series.now, || known.work(db, source, chapter))?;
        rows.push((chapter.clone(), copy));
    }
    Ok(rows)
}

fn book_ids(
    db: &Connection,
    series: &Series<'_>,
    chapters: &[String],
    known: &Identified,
) -> Result<Vec<(String, Copy)>> {
    if series.connection == "native-folders" {
        return native_ids(db, series, chapters, known);
    }
    let (connection, id, now) = (series.connection, series.id.as_str(), series.now);
    let identified = |book: &str| known.work(db, connection, book);
    let create =
        |chapter: &str, book: &str| copies::find_or_create(db, connection, id, chapter, now, || identified(book));
    let adopt = |copy: Copy, book: &str| -> Result<Copy> {
        let listed = db
            .query_row_cached(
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
    if series.single {
        let only = chapters.first().ok_or(Error::Failure("NoSuchElementException"))?;
        return Ok(vec![(only.clone(), adopt(create(WHOLE_SERIES, only)?, only)?)]);
    }
    if let Some(whole) = copies::at(db, connection, id, WHOLE_SERIES)? {
        let was: Option<String> = db
            .query_row_cached(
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

pub fn store_books(
    db: &Connection,
    principal: &str,
    connection: &str,
    listing: &SeriesListing,
    books: &[BookListing],
    now: i64,
) -> Result<()> {
    let single = books.len() == 1;
    let series = Series {
        principal,
        connection,
        id: contract(&listing.id)?,
        name: series_name(&listing.name),
        created_at: &listing.created_at,
        single,
        now,
    };
    let chapters: Vec<String> = books.iter().map(|b| contract(&b.id)).collect::<Result<_>>()?;
    let isbns: HashMap<String, Option<String>> = chapters
        .iter()
        .zip(books)
        .map(|(c, b)| (c.clone(), matching::isbn13(b.isbn.as_deref())))
        .collect();
    let private = crate::members::is_private(db, &listing.section)?;
    let ids = if private || crate::members::is_shared(db, &listing.section)? {
        book_ids(db, &series, &chapters, &Identified::none())?
    } else {
        let told = chapters
            .iter()
            .zip(books)
            .filter_map(|(chapter, book)| {
                let isbn = isbns.get(chapter)?.clone()?;
                Some((chapter.clone(), (isbn, book.recorded())))
            })
            .collect();
        book_ids(db, &series, &chapters, &Identified(told))?
    };
    let works = distinct(ids.iter().map(|(_, copy)| copy.work.clone()));
    let mut known = HashSet::new();
    for work in &works {
        if db
            .query_row_cached("SELECT 1 FROM catalog_book WHERE book_id=? LIMIT 1", [work], |_| Ok(()))
            .optional()?
            .is_some()
        {
            known.insert(work.clone());
        }
    }
    let first_sync: bool = db.query_row_cached(
        "SELECT NOT EXISTS (SELECT 1 FROM catalog_sync WHERE connection_id=? AND finished_at IS NOT NULL)",
        [connection],
        |r| r.get(0),
    )?;
    db.execute(
        "DELETE FROM catalog_book WHERE connection_id=? AND upstream_series=?",
        params![connection, series.id],
    )?;
    let by_chapter: HashMap<&str, &Copy> = ids.iter().map(|(c, copy)| (c.as_str(), copy)).collect();
    insert_books(db, &series, books, &chapters, &by_chapter, &isbns)?;
    if !first_sync {
        for work in works.iter().filter(|w| !known.contains(*w)) {
            if private {
                events::emit(db, events::added(principal, work), now)?;
            } else {
                events::emit_to_all(db, events::BOOK_ADDED, work, work, now)?;
            }
        }
    }
    if !single {
        store_progress(db, &series, books, &chapters)?;
    }
    sum_up(db, &series, books, &chapters, &by_chapter)?;
    own_details::books_synced(db, connection, &series.id)
}

fn distinct(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    items.filter(|i| seen.insert(i.clone())).collect()
}

fn insert_books(
    db: &Connection,
    series: &Series<'_>,
    books: &[BookListing],
    chapters: &[String],
    ids: &HashMap<&str, &Copy>,
    isbns: &HashMap<String, Option<String>>,
) -> Result<()> {
    let single = series.single;
    let mut insert = db.prepare_cached(
        "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, position, number, title, sort_title,
             summary, genres, release_year, language, isbn, word_count, pages, age_rating, readable, added_at, copy_id, tags, format, isbn13, only_chapter, recorded)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    let mut people = Vec::new();
    for (index, (book, chapter)) in books.iter().zip(chapters).enumerate() {
        let copy = ids
            .get(chapter.as_str())
            .ok_or(Error::Failure("NoSuchElementException"))?;
        let title = title(book, &series.name, single, index);
        let key = if single { WHOLE_SERIES } else { chapter.as_str() };
        insert.execute(rusqlite::params_from_iter::<[&dyn rusqlite::ToSql; 24]>([
            &series.connection,
            &series.id,
            &key,
            &crate::works::canonical(db, &copy.work)?,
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
            &single.then_some(chapter),
            &book.recorded(),
        ]))?;
        for (at, (person, name)) in writers(book)?.into_iter().enumerate() {
            people.push((key, person, name, at));
        }
    }
    let mut writer = db.prepare_cached("INSERT OR IGNORE INTO catalog_writer VALUES(?,?,?,?,?,?)")?;
    for (key, person, name, at) in people {
        writer.execute(params![series.connection, series.id, key, person, name, count(at)])?;
    }
    Ok(())
}

fn store_progress(db: &Connection, series: &Series<'_>, books: &[BookListing], chapters: &[String]) -> Result<()> {
    let mut progress = db.prepare_cached(
        "INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
         VALUES(?,?,?,?,?,?)
         ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
             anchor=CASE WHEN pages_read=excluded.pages_read THEN anchor END,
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

fn sum_up(
    db: &Connection,
    series: &Series<'_>,
    books: &[BookListing],
    chapters: &[String],
    ids: &HashMap<&str, &Copy>,
) -> Result<()> {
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
    let works = distinct(ids.values().map(|copy| copy.work.clone()))
        .iter()
        .map(|work| crate::works::canonical(db, work))
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    db.execute(
        "UPDATE catalog_series SET book_count=?, detail_changed_at=? || ':' || changed_at, first_book=?, author=? WHERE connection_id=? AND upstream_id=?",
        params![count(works.len()), FORMAT, first, author, series.connection, series.id],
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
