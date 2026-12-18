//! What Home reads of the catalogue (Kotlin `Catalog.everyBook`, `snapshotIndex`, `household`, `newestSeries` and
//! `kavitaProgress`, and the books a reader has a place in), with Kotlin's SQL and orders.

use std::collections::HashMap;

use rusqlite::{Connection, params};
use wordperch_domain::reading::kavita::KavitaProgress;
use wordperch_library_protocol::AgeLimit;

use crate::catalog::query::{self, View};
use crate::catalog::text;

/// One book of the catalogue as Home picks from it (`CatalogBook` from `everyBook`): no summary.
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: String,
    pub title: String,
    /// The Kavita series, as the API writes it.
    pub upstream_series: String,
    pub number: Option<f64>,
    pub position: i64,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub word_count: i64,
    pub series_books: i64,
    pub library_id: String,
    /// Each writer's ID (as the API writes it) and name, in the book's order.
    pub writers: Vec<(String, String)>,
    pub age_rating: i64,
    pub connection: String,
}

impl Book {
    pub fn author(&self) -> Option<&str> {
        self.writers.first().map(|(_, name)| name.as_str())
    }

    /// `Catalog.allows`: in one of `libraries` (as the API writes them) and within `age`.
    pub fn allowed(&self, libraries: &[String], age: Option<AgeLimit>) -> bool {
        if !libraries.contains(&self.library_id) {
            return false;
        }
        match age.filter(|a| a.rating > 0) {
            None => true,
            Some(age) if self.age_rating <= 0 => age.include_unrated,
            Some(age) => self.age_rating <= i64::from(age.rating),
        }
    }
}

/// A genre or tag list as the catalogue keeps it, each through `genreName`.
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

/// JDBC's `getInt` or `getLong`: 0 for `NULL`.
fn int(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<i64> {
    Ok(r.get::<_, Option<i64>>(at)?.unwrap_or(0))
}

/// `everyBook`: every book in every library, in the catalogue's order.
pub fn every_book(db: &Connection) -> rusqlite::Result<Vec<Book>> {
    let mut writers: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut statement = db.prepare(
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
            .push((query::qualify(&r.get::<_, String>(3)?), r.get(4)?));
    }
    let mut statement = db.prepare(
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
            upstream_series: query::qualify(&series),
            number: r.get(4)?,
            position: int(r, 5)?,
            genres: labels(r.get::<_, Option<String>>(6)?.as_deref()),
            word_count: int(r, 8)?,
            series_books: int(r, 13)?,
            library_id: query::qualify(&r.get::<_, String>(14)?),
            writers: writers
                .get(&format!("{from}\u{1f}{series}\u{1f}{chapter}"))
                .cloned()
                .unwrap_or_default(),
            tags: labels(r.get::<_, Option<String>>(16)?.as_deref()),
            age_rating: int(r, 17)?,
            connection: from,
        })
    })?;
    books.collect()
}

/// `snapshotIndex`: the books by ID (the last of each ID kept, as `associateBy` does) and by Kavita series.
pub fn index(books: &[Book]) -> (HashMap<&str, &Book>, HashMap<&str, Vec<&Book>>) {
    let mut by_id = HashMap::new();
    let mut by_series: HashMap<&str, Vec<&Book>> = HashMap::new();
    for b in books {
        by_id.insert(b.id.as_str(), b);
        by_series.entry(b.upstream_series.as_str()).or_default().push(b);
    }
    (by_id, by_series)
}

/// One of the household's books as the edition matches it to themes (`household`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    pub id: String,
    pub title: String,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
}

/// `Catalog.household`: every book once, the active library's copy first, by ID.
pub fn household(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Labelled>> {
    let mut statement = db.prepare(
        "
            SELECT b.book_id, b.title, b.genres, b.tags FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
            ORDER BY b.book_id, b.connection_id=? DESC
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

/// A Kavita series as Home lists it (`UpstreamSeries`): the library's own series ID, the section as the API writes
/// it, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub library_id: String,
    pub name: String,
}

/// `newestSeries`: the active library's newest series the reader may see, newest first, each with its main writer;
/// with `only`, just those series.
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
        format!("AND s.upstream_id IN ({})", vec!["?"; o.len()].join(","))
    });
    let sql = format!(
        "
                SELECT s.upstream_id, s.library_id, s.name, s.author FROM catalog_series s
                WHERE s.connection_id=? {filter}
                AND EXISTS (SELECT 1 FROM catalog_book b WHERE b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
                    AND {})
                ORDER BY s.added_at DESC, length(s.upstream_id) DESC, s.upstream_id DESC LIMIT ?
            ",
        view.visible()
    );
    let mut args: Vec<rusqlite::types::Value> = vec![view.connection.clone().into()];
    args.extend(only.unwrap_or_default().iter().map(|id| id.clone().into()));
    args.push(limit.into());
    let mut statement = db.prepare(&sql)?;
    let rows = statement.query_map(rusqlite::params_from_iter(args), |r| {
        Ok((
            Series {
                id: r.get(0)?,
                library_id: query::qualify(&r.get::<_, String>(1)?),
                name: r.get(2)?,
            },
            r.get(3)?,
        ))
    })?;
    rows.collect()
}

/// `Catalog.kavitaProgress`, by book, in the order Kotlin's map keeps: a book listed twice keeps its first place
/// and its last row.
pub fn kavita_progress(
    db: &Connection,
    principal: &str,
    connection: &str,
) -> rusqlite::Result<Vec<(String, KavitaProgress)>> {
    let mut out: Vec<(String, KavitaProgress)> = Vec::new();
    let mut statement = db.prepare(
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
        match out.iter_mut().find(|(known, _)| *known == id) {
            Some(slot) => slot.1 = progress,
            None => out.push((id, progress)),
        }
    }
    Ok(out)
}

/// The Kavita series of the books the reader has a place in, most recently saved first, at most twelve.
pub fn in_progress(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare(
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
