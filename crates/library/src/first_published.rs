mod service;

use std::collections::HashMap;

use rusqlite::{Connection, params};
use wordperch_library_api::catalog::query::{View, scoped};
use wordperch_library_api::first_published::Learned;
use wordperch_store::CachedReads as _;

use crate::catalog::query::{JOINED, view_visible};
use crate::works::canonical;

const ORDER: &str = "CASE f.origin WHEN 'admin' THEN 0 WHEN 'library' THEN 1 ELSE 2 END, f.origin";

fn year_of(book: &str) -> String {
    format!(
        "(SELECT f.year FROM work_first_published f WHERE f.book_id={book}
             OR f.book_id IN (SELECT alias FROM work_alias WHERE work_id={book}) ORDER BY {ORDER} LIMIT 1)"
    )
}

pub fn keep_first_published(db: &Connection, learned: Learned<'_>, now: i64) -> rusqlite::Result<()> {
    let Learned { book, origin, year } = learned;
    let book = canonical(db, book)?;
    match year.filter(|year| *year != 0) {
        Some(year) => db.execute(
            "INSERT INTO work_first_published(book_id, origin, year, learned_at) VALUES(?,?,?,?)
             ON CONFLICT(book_id, origin) DO UPDATE SET year=excluded.year, learned_at=excluded.learned_at",
            params![book, origin, year, now],
        )?,
        None => db.execute(
            "DELETE FROM work_first_published WHERE book_id=? AND origin=?",
            [book.as_str(), origin],
        )?,
    };
    Ok(())
}

fn any_known(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row_cached("SELECT EXISTS(SELECT 1 FROM work_first_published)", [], |row| {
        row.get(0)
    })
}

pub fn first_published(db: &Connection, books: &[&str]) -> rusqlite::Result<HashMap<String, i32>> {
    if books.is_empty() || !any_known(db)? {
        return Ok(HashMap::new());
    }
    let asked = serde_json::to_string(books).unwrap_or_default();
    db.prepare_cached(&format!(
        "SELECT book, year FROM (SELECT asked.value AS book, {} AS year FROM json_each(?) asked) WHERE year IS NOT NULL",
        year_of("asked.value")
    ))?
    .query_map([asked], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

pub fn series_published(view: &View, db: &Connection) -> rusqlite::Result<HashMap<String, (i32, i32)>> {
    if !any_known(db)? {
        return Ok(HashMap::new());
    }
    let mut published: HashMap<String, (i32, i32)> = db
        .prepare_cached(&format!(
            "SELECT source, series, min(year), max(year) FROM (
             SELECT b.connection_id AS source, b.upstream_series AS series, {} AS year {JOINED}
             WHERE s.book_count > 1 AND {}
         ) GROUP BY source, series HAVING count(*) = count(year)",
            year_of("b.book_id"),
            view_visible(view)
        ))?
        .query_map([], |row| {
            let id = scoped(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
            Ok((id, (row.get(2)?, row.get(3)?)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (series, books) in crate::catalog::query::placements(view, db)?.books() {
        published.remove(&series);
        let years = first_published(db, &books)?;
        let every = books.iter().all(|book| years.contains_key(*book));
        let span = years.values().min().copied().zip(years.values().max().copied());
        if let Some(span) = span.filter(|_| every) {
            published.insert(series, span);
        }
    }
    Ok(published)
}
