mod held;
mod service;

pub use held::{gone, held, last_read, several};
use rusqlite::{Connection, OptionalExtension as _, params};
pub use wordperch_library_api::copies::Copy;
use wordperch_store::CachedReads as _;
use wordperch_store::Result;

use crate::fitting::NATIVE;

const COLUMNS: &str = "id, work_id, upstream_series, upstream_chapter, connection_id";

fn one(db: &Connection, sql: &str, args: &[&str]) -> rusqlite::Result<Option<Copy>> {
    db.query_row_cached(sql, rusqlite::params_from_iter(args), |r| {
        Ok(Copy {
            id: r.get(0)?,
            work: r.get(1)?,
            series: r.get(2)?,
            chapter: r.get(3)?,
            connection: r.get(4)?,
        })
    })
    .optional()
}

pub fn candidates(db: &Connection, work: &str, principal: &str, edition: Option<&str>) -> rusqlite::Result<Vec<Copy>> {
    db.prepare_cached("SELECT c.id,c.work_id,c.upstream_series,c.upstream_chapter,c.connection_id
        FROM library_copy c LEFT JOIN catalog_book b ON b.copy_id=c.id
        LEFT JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
        LEFT JOIN library_member m ON m.connection_id=CASE WHEN c.connection_id='native-folders' THEN s.library_id ELSE c.connection_id END
        LEFT JOIN library_priority p ON p.connection_id=COALESCE(m.connection_id,c.connection_id)
        LEFT JOIN library_copy_edition ce ON ce.copy_id=c.id
        LEFT JOIN reading_checkpoint cp ON cp.edition_id=ce.edition_id AND cp.principal_id=?2
        LEFT JOIN reader_open_edition op ON op.edition_id=ce.edition_id AND op.principal_id=?2
        WHERE (c.work_id=?1 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?1)) AND c.missing_since IS NULL
        AND NOT EXISTS(SELECT 1 FROM private_copy own WHERE own.id=c.id AND own.owner_id IS NOT ?2)
        AND (?3 IS NULL OR ce.edition_id=?3 OR
        (c.work_id=(SELECT series_id FROM reading_edition WHERE id=?3) AND NOT EXISTS(SELECT 1 FROM library_copy_edition WHERE edition_id=?3)))
        GROUP BY c.id ORDER BY COALESCE(b.recorded,0),MAX(MAX(COALESCE(cp.saved_at,0),COALESCE(op.opened_at,0))) DESC, COALESCE(p.rank,m.position,0),c.linked_at,c.id")?
        .query_map(params![crate::works::canonical(db,work)?,principal,edition],|r|Ok(Copy{id:r.get(0)?,work:r.get(1)?,series:r.get(2)?,chapter:r.get(3)?,connection:r.get(4)?}))?.collect()
}

pub fn of(db: &Connection, connection: &str, work: &str) -> rusqlite::Result<Option<Copy>> {
    let text_first = if connection == NATIVE {
        "EXISTS(SELECT 1 FROM catalog_book b WHERE b.copy_id=library_copy.id AND b.recorded=1),"
    } else {
        ""
    };
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND work_id=? ORDER BY missing_since IS NOT NULL, {text_first} id IN (SELECT id FROM private_copy), linked_at, id LIMIT 1"
        ),
        &[connection, work],
    )
}

pub fn all(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Copy>> {
    db.prepare_cached(&format!("SELECT {COLUMNS} FROM library_copy WHERE connection_id=?"))?
        .query_map([connection], |r| {
            Ok(Copy {
                id: r.get(0)?,
                work: r.get(1)?,
                series: r.get(2)?,
                chapter: r.get(3)?,
                connection: r.get(4)?,
            })
        })?
        .collect()
}

pub fn at(db: &Connection, connection: &str, series: &str, chapter: &str) -> rusqlite::Result<Option<Copy>> {
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND upstream_series=? AND upstream_chapter=?"
        ),
        &[connection, series, chapter],
    )
}

pub fn listed(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<Option<(String, String)>> {
    db.query_row_cached(
        "SELECT c.id,b.book_id FROM library_copy c JOIN catalog_book b ON b.copy_id=c.id
         WHERE c.connection_id=? AND c.upstream_chapter=?",
        [connection, chapter],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

pub fn open_to_sources(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT count(*)>0 AND NOT EXISTS (SELECT 1 FROM library_copy c JOIN ai_private_book p ON p.book_id=c.work_id
            WHERE c.connection_id=?1 AND c.upstream_chapter=?2)
         FROM library_copy WHERE connection_id=?1 AND upstream_chapter=?2",
        [connection, chapter],
        |r| r.get(0),
    )
}

pub fn open_to_all(db: &Connection, book: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT copy_id FROM catalog_book WHERE book_id=? AND copy_id NOT IN (SELECT id FROM private_copy)
         ORDER BY copy_id LIMIT 1",
        [crate::works::canonical(db, book)?],
        |r| r.get(0),
    )
    .optional()
}

pub fn added(db: &Connection, book: &str) -> rusqlite::Result<Option<(String, bool)>> {
    let book = crate::works::canonical(db, book)?;
    db.query_row_cached(
        "SELECT c.upstream_chapter,EXISTS(SELECT 1 FROM catalog_book o WHERE o.book_id=b.book_id AND o.copy_id<>b.copy_id
            AND o.copy_id NOT IN (SELECT id FROM private_copy))
         FROM catalog_book b JOIN library_copy c ON c.id=b.copy_id
         JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         JOIN library_member m ON m.connection_id=s.library_id AND m.provider='added'
         WHERE b.book_id=? AND b.connection_id='native-folders' ORDER BY b.copy_id LIMIT 1",
        [book],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

pub fn alone(db: &Connection, connection: &str, chapter: &str) -> rusqlite::Result<bool> {
    let Some((copy, book)) = listed(db, connection, chapter)? else {
        return Ok(true);
    };
    db.query_row_cached(
        "SELECT ?1=?2 AND NOT EXISTS(SELECT 1 FROM library_copy WHERE work_id=?2 AND id<>?1)
            AND NOT EXISTS(SELECT 1 FROM work_alias WHERE ?2 IN (alias,work_id))",
        [&copy, &book],
        |r| r.get::<_, bool>(0),
    )
    .and_then(|alone| Ok(alone && !crate::works::joined_by_others(db, &book, &copy)?))
}

pub fn first_of(db: &Connection, connection: &str, series: &str) -> rusqlite::Result<Option<Copy>> {
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND upstream_series=? ORDER BY length(upstream_chapter), upstream_chapter LIMIT 1"
        ),
        &[connection, series],
    )
}

pub fn find_or_create(
    db: &Connection,
    connection: &str,
    series: &str,
    chapter: &str,
    now: i64,
    identified: impl FnOnce() -> rusqlite::Result<Option<String>>,
) -> Result<Copy> {
    if let Some(copy) = at(db, connection, series, chapter)? {
        return Ok(copy);
    }
    let id = wordperch_store::uuid()?;
    let joined = identified()?;
    if joined.is_none() {
        db.execute("INSERT INTO library_series(id) VALUES(?)", [&id])?;
    }
    db.execute(
        "INSERT OR IGNORE INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
         VALUES(?,?,?,?,?,?,?)",
        params![
            id,
            joined.as_deref().unwrap_or(&id),
            connection,
            series,
            chapter,
            if joined.is_none() { "origin" } else { "identifier" },
            now
        ],
    )?;
    let copy = at(db, connection, series, chapter)?.ok_or(wordperch_store::Error::Internal("Check failed."))?;
    if copy.id != id && joined.is_none() {
        db.execute("DELETE FROM library_series WHERE id=?", [&id])?;
    }
    Ok(copy)
}

pub fn join(db: &Connection, copy: &Copy, joined: &str, now: i64) -> rusqlite::Result<bool> {
    if !unclaimed(db, &copy.work, &copy.id)? {
        return Ok(false);
    }
    db.execute(
        "UPDATE library_copy SET work_id=?, link='identifier', linked_at=? WHERE id=?",
        params![joined, now, copy.id],
    )?;
    db.execute("DELETE FROM library_series WHERE id=?", [&copy.work])?;
    Ok(true)
}

pub(crate) fn unclaimed(db: &Connection, work: &str, id: &str) -> rusqlite::Result<bool> {
    let own = ["library_copy", "library_series", "catalog_book"];
    let names = ["book_id", "work_id", "series_id", "work_a", "work_b", "alias"];
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for table in &tables {
        let columns: Vec<String> = db
            .prepare("SELECT name FROM pragma_table_info(?)")?
            .query_map([table], |r| r.get::<_, String>(0))?
            .filter(|c| c.as_ref().map_or(true, |c| names.contains(&c.as_str())))
            .collect::<rusqlite::Result<_>>()?;
        for column in &columns {
            if own.contains(&table.as_str()) && column != "work_id" && column != "book_id" {
                continue;
            }
            let quoted = table.replace('"', "\"\"");
            let used = if table == "library_copy" {
                db.query_row(
                    &format!("SELECT 1 FROM \"{quoted}\" WHERE {column}=? AND id<>? LIMIT 1"),
                    params![work, id],
                    |_| Ok(()),
                )
            } else {
                db.query_row(
                    &format!("SELECT 1 FROM \"{quoted}\" WHERE {column}=? LIMIT 1"),
                    [work],
                    |_| Ok(()),
                )
            }
            .optional()?
            .is_some();
            if used && !matches!(table.as_str(), "catalog_book" | "offline_access") {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn move_to(db: &Connection, copy: &str, chapter: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE library_copy SET upstream_chapter=? WHERE id=?",
        params![chapter, copy],
    )?;
    Ok(())
}
