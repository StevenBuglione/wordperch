mod books;
mod listed;
mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::utf16;
use wordperch_library_provider_api::{AgeLimit, BookListing, SeriesListing};
use wordperch_store::{Error, Result};

use super::text::{self, FORMAT};
use crate::matching;
pub(crate) use books::release_year;
pub use books::store_books;
pub use wordperch_library_api::catalog::sync::{Finish, SyncState};

pub fn fill_isbn13(db: &Connection, connection: &str) -> rusqlite::Result<usize> {
    let found: Vec<(i64, String)> = {
        let mut query = db.prepare_cached(
            "SELECT rowid, isbn FROM catalog_book WHERE isbn13 IS NULL AND isbn IS NOT NULL AND connection_id=?",
        )?;
        let rows = query.query_map([connection], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        rows.filter_map(|row| {
            row.map(|(id, isbn)| matching::isbn13(Some(&isbn)).map(|isbn| (id, isbn)))
                .transpose()
        })
        .collect::<rusqlite::Result<_>>()?
    };
    let mut update = db.prepare_cached("UPDATE catalog_book SET isbn13=? WHERE rowid=?")?;
    for (row, isbn) in &found {
        update.execute(params![isbn, row])?;
    }
    Ok(found.len())
}

pub fn state(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<SyncState>> {
    db.query_row_cached(
        "SELECT started_at, finished_at, series_total, series_done, failure, age_rating, include_unrated FROM catalog_sync WHERE principal_id=? AND connection_id=?",
        params![principal, connection],
        |r| {
            Ok(SyncState {
                started_at: r.get(0)?,
                finished_at: r.get(1)?,
                series_total: r.get(2)?,
                series_done: r.get(3)?,
                failure: r.get(4)?,
                limit: match (r.get(5)?, r.get::<_, Option<bool>>(6)?) {
                    (Some(rating), Some(include_unrated)) => Some(AgeLimit {
                        rating,
                        include_unrated,
                    }),
                    _ => None,
                },
            })
        },
    )
    .optional()
}

pub fn libraries(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<Vec<String>>> {
    let kept: Option<String> = db
        .query_row_cached(
            "SELECT libraries FROM catalog_sync
             WHERE principal_id=? AND connection_id=? AND finished_at IS NOT NULL AND failure IS NULL",
            params![principal, connection],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(kept.and_then(|kept| serde_json::from_str(&kept).ok()))
}

pub fn last_libraries(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Option<Vec<String>>> {
    let kept: Option<String> = db
        .query_row_cached(
            "SELECT libraries FROM catalog_sync WHERE principal_id=? AND connection_id=?",
            params![principal, connection],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(kept.and_then(|kept| serde_json::from_str(&kept).ok()))
}

pub fn ready(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<bool> {
    Ok(state(db, principal, connection)?.is_some_and(|s| s.finished_at.is_some() && s.series_total > 0))
}

pub fn browsable(
    db: &Connection,
    principal: &str,
    connection: &str,
    limit: Option<AgeLimit>,
) -> rusqlite::Result<bool> {
    Ok(state(db, principal, connection)?
        .is_some_and(|s| s.finished_at.is_some() && s.series_total > 0 && (limit.is_none() || s.limit == limit)))
}

pub fn outdated(db: &Connection, connection: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM catalog_series WHERE connection_id=? AND detail_changed_at IS NOT NULL AND detail_changed_at NOT LIKE ? LIMIT 1",
            params![connection, format!("{FORMAT}:%")],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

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

fn series_name(raw: &str) -> String {
    let title = text::reader_title(utf16::trim(raw));
    if utf16::is_blank(&title) { raw.to_owned() } else { title }
}

fn pages_read(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<HashMap<String, i64>> {
    db.prepare_cached(
        "SELECT upstream_series, pages_read FROM catalog_progress WHERE principal_id=? AND connection_id=? AND upstream_chapter='0'",
    )?
    .query_map([principal, connection], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

pub fn store_listed(
    db: &Connection,
    principal: &str,
    connection: &str,
    listed: &[SeriesListing],
    generation: i64,
) -> Result<Vec<String>> {
    let mut previous: HashMap<String, (Option<String>, i64)> = HashMap::new();
    let mut query = db.prepare_cached(
        "SELECT upstream_id, detail_changed_at, changed_at, book_count FROM catalog_series WHERE connection_id=?",
    )?;
    for row in query.query_map([connection], |r| {
        Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, Option<i64>>(3)?))
    })? {
        let (id, detail, books) = row?;
        previous.insert(id, (detail, books.unwrap_or(0)));
    }
    let old_progress = pages_read(db, principal, connection)?;
    let mut ids = Vec::with_capacity(listed.len());
    let mut upsert = db.prepare_cached(
        "INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, word_count, seen)
         VALUES(?,?,?,?,?,?,?,?,?)
         ON CONFLICT(connection_id, upstream_id) DO UPDATE SET library_id=excluded.library_id, name=excluded.name,
             sort_name=excluded.sort_name, added_at=excluded.added_at, changed_at=excluded.changed_at,
             word_count=excluded.word_count, seen=MAX(catalog_series.seen, excluded.seen)",
    )?;
    for row in listed {
        let id = contract(&row.id)?;
        let name = series_name(&row.name);
        let sort_source = row
            .sort_name
            .as_deref()
            .filter(|s| !utf16::is_blank(s))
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
    crate::own_details::series_listed(db, connection, &ids)?;
    crate::own_details::settle(db, connection)?;
    let mut progress = db.prepare_cached(
        "INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
         VALUES(?,?,?,'0',?,?)
         ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
             anchor=CASE WHEN pages_read=excluded.pages_read THEN anchor END,
             pages_read=excluded.pages_read, last_read_at=excluded.last_read_at",
    )?;
    let mut books_due =
        db.prepare_cached("UPDATE catalog_series SET detail_changed_at=NULL WHERE connection_id=? AND upstream_id=?")?;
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
        let moved = before.is_some_and(|b| b.1 > 1) && old_progress.get(id) != Some(&i64::from(row.pages_read));
        let current = format!("{FORMAT}:{}", row.revision);
        if before.is_none_or(|b| b.0.as_deref() != Some(current.as_str())) || moved {
            if moved {
                books_due.execute([connection, id])?;
            }
            stale.push(id.clone());
        }
    }
    Ok(stale)
}

pub fn totals(db: &Connection, principal: &str, connection: &str, total: usize, done: usize) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_sync SET finished_at=CASE WHEN series_total=0 AND ?1>0 THEN NULL ELSE finished_at END,
             series_total=?1, series_done=?2 WHERE principal_id=?3 AND connection_id=?4",
        params![count(total), count(done), principal, connection],
    )?;
    Ok(())
}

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

pub fn finish(db: &Connection, sync: Finish<'_>, now: i64) -> rusqlite::Result<()> {
    let Finish {
        principal,
        connection,
        generation,
        restricted,
        libraries,
    } = sync;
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
    crate::own_details::settle(db, connection)?;
    crate::own_details::clear(db, connection)?;
    db.execute(
        "UPDATE catalog_sync SET finished_at=?, libraries=?, series_done=series_total WHERE principal_id=? AND connection_id=?",
        params![
            now,
            serde_json::Value::from(libraries).to_string(),
            principal,
            connection
        ],
    )?;
    Ok(())
}

pub fn sql_list(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",")
}
