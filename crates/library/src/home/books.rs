mod service;

use std::collections::HashMap;

use rusqlite::{Connection, params};
use wordperch_core::reading::kavita::KavitaProgress;

use crate::catalog::query::{self, View};
use crate::catalog::text;
use wordperch_library_api::catalog::query::{resolve, scoped, section};
pub use wordperch_library_api::home::books::{Book, Series};

fn labels(raw: Option<&str>) -> Vec<String> {
    match raw {
        None | Some("[]") => Vec::new(),
        Some(raw) => serde_json::from_str::<Vec<String>>(raw)
            .unwrap_or_default()
            .iter()
            .filter_map(|g| text::genre_name(g))
            .collect(),
    }
}

fn int(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<i64> {
    Ok(r.get::<_, Option<i64>>(at)?.unwrap_or(0))
}

type At = (String, String, String);

fn placed(db: &Connection) -> rusqlite::Result<HashMap<At, String>> {
    db.prepare_cached(
        "SELECT b.connection_id, b.upstream_series, b.upstream_chapter, p.connection_id, p.upstream_series
         FROM copy_series p CROSS JOIN catalog_book b ON b.copy_id=p.copy_id",
    )?
    .query_map([], |row| {
        let shown_in = scoped(row.get_ref(3)?.as_str()?, row.get_ref(4)?.as_str()?);
        Ok(((row.get(0)?, row.get(1)?, row.get(2)?), shown_in))
    })?
    .collect()
}

fn credited(db: &Connection) -> rusqlite::Result<HashMap<At, Vec<(String, String)>>> {
    let mut found: HashMap<At, Vec<(String, String)>> = HashMap::new();
    let mut statement = db.prepare_cached(
        "SELECT b.connection_id, b.upstream_series, b.upstream_chapter, k.person_id, k.connection_id, k.author_id
         FROM copy_writer k CROSS JOIN catalog_book b ON b.copy_id=k.copy_id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let own = scoped(row.get_ref(0)?.as_str()?, row.get_ref(3)?.as_str()?);
        let author = scoped(row.get_ref(4)?.as_str()?, row.get_ref(5)?.as_str()?);
        found
            .entry((row.get(0)?, row.get(1)?, row.get(2)?))
            .or_default()
            .push((own, author));
    }
    Ok(found)
}

pub fn every_book(db: &Connection) -> rusqlite::Result<Vec<Book>> {
    let mut writers: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut statement = db.prepare_cached(
        "SELECT connection_id, upstream_series, upstream_chapter, person_id, name FROM catalog_writer ORDER BY position",
    )?;
    let mut rows = statement.query([])?;
    while let Some(r) = rows.next()? {
        let key = format!(
            "{}\u{1f}{}\u{1f}{}",
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?
        );
        writers
            .entry(key)
            .or_default()
            .push((scoped(&r.get::<_, String>(0)?, &r.get::<_, String>(3)?), r.get(4)?));
    }
    let mut shown_in = placed(db)?;
    let mut credited = credited(db)?;
    let mut statement = db.prepare_cached(
        "
                SELECT b.book_id, b.title, b.upstream_series, b.upstream_chapter, b.number, b.position, b.genres, b.release_year, b.word_count, b.pages,
                    b.readable, b.added_at, s.name, s.book_count, s.library_id, b.connection_id, b.tags, b.age_rating, b.language
                FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series ORDER BY b.position, COALESCE(b.number, 0), b.connection_id, b.upstream_series
            ",
    )?;
    let books = statement.query_map([], |r| {
        let from: String = r.get(15)?;
        let series: String = r.get(2)?;
        let chapter: String = r.get(3)?;
        Ok(Book {
            id: r.get(0)?,
            title: r.get(1)?,
            upstream_series: scoped(&from, &series),
            number: r.get(4)?,
            position: int(r, 5)?,
            genres: labels(r.get::<_, Option<String>>(6)?.as_deref()),
            word_count: int(r, 8)?,
            series_books: int(r, 13)?,
            library_id: section(&from, &r.get::<_, String>(14)?),
            writers: writers
                .get(&format!("{from}\u{1f}{series}\u{1f}{chapter}"))
                .cloned()
                .unwrap_or_default(),
            tags: labels(r.get::<_, Option<String>>(16)?.as_deref()),
            age_rating: int(r, 17)?,
            credited: credited
                .remove(&(from.clone(), series.clone(), chapter.clone()))
                .unwrap_or_default(),
            shown_in: shown_in.remove(&(from.clone(), series, chapter)),
            connection: from,
        })
    })?;
    books.collect()
}

pub fn index(books: &[Book]) -> (HashMap<&str, &Book>, HashMap<&str, Vec<&Book>>) {
    let mut by_id = HashMap::new();
    let mut by_series: HashMap<&str, Vec<&Book>> = HashMap::new();
    for b in books {
        by_id.insert(b.id.as_str(), b);
        by_series.entry(b.upstream_series.as_str()).or_default().push(b);
    }
    (by_id, by_series)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    pub id: String,
    pub title: String,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
}

pub fn household(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Labelled>> {
    let mut statement = db.prepare_cached(
        "
            SELECT b.book_id, b.title, b.genres, b.tags FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
            ORDER BY b.book_id, EXISTS(SELECT 1 FROM private_copy own WHERE own.id=b.copy_id), b.connection_id=? DESC
        ",
    )?;
    let mut out: Vec<Labelled> = Vec::new();
    let mut rows = statement.query([connection])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        if out.last().is_some_and(|b| b.id == id) {
            continue;
        }
        out.push(Labelled {
            id,
            title: r.get(1)?,
            genres: labels(r.get::<_, Option<String>>(2)?.as_deref()),
            tags: labels(r.get::<_, Option<String>>(3)?.as_deref()),
        });
    }
    Ok(out)
}

pub fn newest_series(
    db: &Connection,
    view: &View,
    limit: i64,
    only: Option<&[String]>,
) -> rusqlite::Result<Vec<(Series, Option<String>)>> {
    if only.is_some_and(<[String]>::is_empty) {
        return Ok(Vec::new());
    }
    let filter = only.map_or_else(String::new, |o| {
        format!(
            "AND (s.connection_id,s.upstream_id) IN (VALUES {})",
            vec!["(?,?)"; o.len()].join(",")
        )
    });
    let sql = format!(
        "
                SELECT s.upstream_id, s.library_id, s.name, s.author,s.connection_id FROM catalog_series s
                WHERE 1=1 {filter}
                AND EXISTS (SELECT 1 FROM catalog_book b WHERE b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
                    AND {})
                ORDER BY s.added_at DESC, length(s.upstream_id) DESC, s.upstream_id DESC LIMIT ?
            ",
        query::view_visible(view)
    );
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    let current = view.sources.first().map_or("", |s| s.connection.as_str());
    for id in only.unwrap_or_default() {
        let (connection, raw) = resolve(current, id).unwrap_or_default();
        args.push(connection.into());
        args.push(raw.to_owned().into());
    }
    args.push(limit.into());
    let mut statement = db.prepare_cached(&sql)?;
    let rows = statement.query_map(rusqlite::params_from_iter(args), |r| {
        Ok((
            Series {
                id: scoped(&r.get::<_, String>(4)?, &r.get::<_, String>(0)?),
                library_id: section(&r.get::<_, String>(4)?, &r.get::<_, String>(1)?),
                name: r.get(2)?,
            },
            r.get(3)?,
        ))
    })?;
    rows.collect()
}

pub fn kavita_progress(
    db: &Connection,
    principal: &str,
    connection: &str,
) -> rusqlite::Result<Vec<(String, KavitaProgress)>> {
    let mut out: Vec<(String, KavitaProgress)> = Vec::new();
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut statement = db.prepare_cached(
        "
            SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p
            JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.connection_id=? AND p.pages_read > 0
        ",
    )?;
    let mut rows = statement.query(params![principal, connection])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let progress = KavitaProgress {
            pages_read: r.get::<_, Option<i32>>(1)?.unwrap_or(0),
            pages: r.get::<_, Option<i32>>(2)?.unwrap_or(0),
            last_read_at: r.get(3)?,
        };
        if let Some(slot) = place.get(&id).and_then(|at| out.get_mut(*at)) {
            slot.1 = progress;
        } else {
            place.insert(id.clone(), out.len());
            out.push((id, progress));
        }
    }
    Ok(out)
}

pub fn in_progress(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached(
        "
                    SELECT s.upstream_series FROM reading_checkpoint c
                    JOIN reading_edition e ON e.id = c.edition_id
                    JOIN library_copy s ON s.work_id = e.series_id
                    WHERE c.principal_id = ? AND s.connection_id = ?
                    GROUP BY s.upstream_series ORDER BY MAX(c.rowid) DESC LIMIT 12
                ",
    )?
    .query_map(params![principal, connection], |r| r.get(0))?
    .collect()
}
