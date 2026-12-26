use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::Connection;

use crate::fitting::NATIVE;

use super::visible::view_allows;
use super::{BOOK_COLUMNS, Book, JOINED, PREFERENCE, View, added, marks, placements, read_book, scoped};

const PRIVATE: &str =
    "(b.connection_id='native-folders' AND EXISTS(SELECT 1 FROM private_copy own WHERE own.id=b.copy_id))";

pub fn series_of(
    this: &View,
    db: &Connection,
    connection: &str,
    books: &[String],
) -> rusqlite::Result<Vec<(String, String)>> {
    if books.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT b.book_id, b.upstream_series, b.connection_id, b.rowid FROM catalog_book b WHERE b.book_id IN ({})
         ORDER BY {PRIVATE} DESC, b.connection_id=?",
        marks(books.len())
    );
    let args: Vec<&str> = books.iter().map(String::as_str).chain([connection]).collect();
    let placements = placements(this, db)?;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(args))?;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        let series = match placements.series_of(r.get(3)?) {
            Some(placed) => placed,
            None => scoped(&r.get::<_, String>(2)?, &r.get::<_, String>(1)?),
        };
        if let Some(entry) = at.get(&book).and_then(|&i| out.get_mut(i)) {
            entry.1 = series;
        } else {
            at.insert(book.clone(), out.len());
            out.push((book, series));
        }
    }
    Ok(out)
}

pub fn writers_of(this: &View, db: &Connection, books: &[String]) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    if books.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = format!(
        "SELECT b.book_id, w.person_id, b.connection_id, b.rowid FROM catalog_book b
            JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            WHERE b.book_id IN ({}) AND (NOT {PRIVATE} OR NOT EXISTS (SELECT 1 FROM catalog_book o
                WHERE o.book_id=b.book_id AND o.copy_id NOT IN (SELECT id FROM private_copy)))",
        marks(books.len())
    );
    let credits = added(this, db)?.credits;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(books))?;
    while let Some(r) = rows.next()? {
        let writer = scoped(&r.get::<_, String>(2)?, &r.get::<_, String>(1)?);
        out.entry(r.get(0)?)
            .or_default()
            .push(credits.author_of(r.get(3)?, &writer).map_or(writer, |(id, _)| id));
    }
    Ok(out)
}

pub fn book(db: &Connection, connection: &str, id: &str) -> rusqlite::Result<Option<Book>> {
    use rusqlite::OptionalExtension as _;
    let text_first = if connection == NATIVE { "b.recorded," } else { "" };
    db.query_row_cached(
        &format!(
            "SELECT {BOOK_COLUMNS}, b.age_rating {JOINED} WHERE b.book_id=? AND +b.connection_id=? ORDER BY {text_first} {PRIVATE}, b.copy_id LIMIT 1"
        ),
        [id, connection],
        |r| read_book(r, 21),
    )
    .optional()
}

pub(super) fn copies_open_to(db: &Connection, person: &str, id: &str) -> rusqlite::Result<Vec<(String, Book)>> {
    db.prepare_cached(&format!(
        "SELECT {BOOK_COLUMNS}, b.age_rating {JOINED} WHERE b.book_id=?
         AND b.copy_id NOT IN (SELECT own.id FROM private_copy own WHERE own.owner_id<>?) ORDER BY {PREFERENCE}"
    ))?
    .query_map([id, person], |r| Ok((r.get(19)?, read_book(r, 21)?)))?
    .collect()
}

pub fn book_of(db: &Connection, person: &str, id: &str) -> rusqlite::Result<Option<Book>> {
    Ok(copies_open_to(db, person, id)?.into_iter().next().map(|(_, book)| book))
}

pub fn view_book(this: &View, db: &Connection, person: &str, id: &str) -> rusqlite::Result<Option<Book>> {
    for (_, copy) in copies_open_to(db, person, id)? {
        if view_allows(this, db, &copy)? {
            return Ok(Some(copy));
        }
    }
    Ok(None)
}

pub fn book_by_copy(db: &Connection, id: &str, copy: &str) -> rusqlite::Result<Option<Book>> {
    use rusqlite::OptionalExtension as _;
    db.query_row_cached(
        &format!("SELECT {BOOK_COLUMNS}, b.age_rating {JOINED} WHERE b.book_id=? AND b.copy_id=?"),
        [&crate::works::canonical(db, id)?, copy],
        |r| read_book(r, 21),
    )
    .optional()
}
