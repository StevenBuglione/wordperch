use rusqlite::{Connection, params};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::copies::{Gone, Held};
use wordperch_store::CachedReads as _;

use crate::catalog::query::view_visible;
use crate::catalog::states::first_creator;
use crate::notebook::metadata_title;

const LISTED: &str = "library_copy c LEFT JOIN catalog_book b ON b.copy_id=c.id
    LEFT JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
    LEFT JOIN library_member m ON m.connection_id=CASE WHEN c.connection_id='native-folders' THEN s.library_id ELSE c.connection_id END";

const GONE: &str = "NOT EXISTS (SELECT 1 FROM private_copy WHERE id=c.id)
    AND CASE WHEN b.copy_id IS NULL THEN c.connection_id='native-folders' OR EXISTS (
            SELECT 1 FROM catalog_sync y WHERE y.connection_id=c.connection_id AND y.finished_at IS NOT NULL)
        ELSE COALESCE(m.enabled,0)=0
            AND NOT EXISTS (SELECT 1 FROM library_active_source a WHERE a.connection_id=c.connection_id) END";

const OF_WORK: &str = "(c.work_id=read.work OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=read.work))";

const NOT_ANOTHERS: &str = "NOT EXISTS (SELECT 1 FROM private_copy own WHERE own.id=c.id AND own.owner_id IS NOT ?1)";

const READ: &str = "SELECT e.id AS edition, COALESCE(a.work_id,e.series_id) AS work, r.at
    FROM (SELECT edition_id, saved_at AS at FROM reading_checkpoint WHERE principal_id=?1
        UNION ALL SELECT edition_id, updated_at FROM reader_note WHERE principal_id=?1) r
    JOIN reading_edition e ON e.id=r.edition_id LEFT JOIN work_alias a ON a.alias=e.series_id";

pub fn held(
    db: &Connection,
    view: &View,
    principal: &str,
    work: &str,
    silent: &[String],
) -> rusqlite::Result<Vec<Held>> {
    let silent = serde_json::to_string(silent).unwrap_or_default();
    let sql = format!(
        "SELECT c.id, b.connection_id, s.library_id, b.format,
            (SELECT o.bytes FROM library_copy_edition ce JOIN reading_edition e ON e.id=ce.edition_id
                JOIN offline_original o ON o.sha256=e.source_sha256 WHERE ce.copy_id=c.id ORDER BY e.rowid DESC LIMIT 1)
         FROM {LISTED} LEFT JOIN library_priority p ON p.connection_id=COALESCE(m.connection_id,c.connection_id)
         WHERE (c.work_id=?2 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
            AND b.recorded=0 AND {NOT_ANOTHERS} AND NOT ({GONE}) AND ({} OR (b.connection_id IN (SELECT value FROM json_each(?3)) AND c.id IN (SELECT ce.copy_id
                FROM library_copy_edition ce LEFT JOIN reading_checkpoint k ON k.edition_id=ce.edition_id AND k.principal_id=?1
                LEFT JOIN reader_open_edition op ON op.edition_id=ce.edition_id AND op.principal_id=?1
                WHERE k.edition_id IS NOT NULL OR op.edition_id IS NOT NULL)))
         ORDER BY COALESCE((SELECT MAX(MAX(COALESCE(k.saved_at,0),COALESCE(op.opened_at,0))) FROM library_copy_edition ce
                LEFT JOIN reading_checkpoint k ON k.edition_id=ce.edition_id AND k.principal_id=?1
                LEFT JOIN reader_open_edition op ON op.edition_id=ce.edition_id AND op.principal_id=?1
                WHERE ce.copy_id=c.id),0) DESC,
            COALESCE(p.rank,m.position,0), c.linked_at, c.id",
        view_visible(view)
    );
    db.prepare_cached(&sql)?
        .query_map(params![principal, crate::works::canonical(db, work)?, silent], |row| {
            let (connection, section): (String, String) = (row.get(1)?, row.get(2)?);
            Ok(Held {
                id: row.get(0)?,
                section: wordperch_library_api::catalog::query::section(&connection, &section),
                connection,
                format: row.get(3)?,
                bytes: row.get(4)?,
            })
        })?
        .collect()
}

pub fn several(db: &Connection, work: &str, principal: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT COUNT(*)>1 FROM library_copy c
         WHERE (c.work_id=?1 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?1)) AND c.missing_since IS NULL
            AND NOT EXISTS (SELECT 1 FROM private_copy own WHERE own.id=c.id AND own.owner_id IS NOT ?2)",
        params![crate::works::canonical(db, work)?, principal],
        |row| row.get(0),
    )
}

pub fn last_read(db: &Connection, principal: &str, work: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached(
        "SELECT copy_id FROM library_copy_edition WHERE edition_id=(
            SELECT e.id FROM reading_edition e
            LEFT JOIN reading_checkpoint k ON k.edition_id=e.id AND k.principal_id=?1
            LEFT JOIN reader_open_edition o ON o.edition_id=e.id AND o.principal_id=?1
            WHERE (e.series_id=?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
                AND (k.edition_id IS NOT NULL OR o.edition_id IS NOT NULL)
            ORDER BY MAX(COALESCE(k.saved_at,0),COALESCE(o.opened_at,0)) DESC, e.rowid DESC LIMIT 1)",
    )?
    .query_map(params![principal, crate::works::canonical(db, work)?], |row| row.get(0))?
    .collect()
}

fn may_miss_one(db: &Connection, principal: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM (SELECT edition_id FROM reading_checkpoint WHERE principal_id=?1
                UNION SELECT edition_id FROM reader_note WHERE principal_id=?1) r
            JOIN reading_edition e ON e.id=r.edition_id LEFT JOIN work_alias a ON a.alias=e.series_id
            WHERE NOT EXISTS (SELECT 1 FROM library_copy c
                WHERE c.work_id=COALESCE(a.work_id,e.series_id)
                    AND EXISTS (SELECT 1 FROM catalog_book b WHERE b.copy_id=c.id)
                    AND (EXISTS (SELECT 1 FROM library_active_source s WHERE s.connection_id=c.connection_id)
                        OR EXISTS (SELECT 1 FROM library_member m WHERE m.connection_id=c.connection_id AND m.enabled=1))
                    AND NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.id=c.id)))",
        [principal],
        |row| row.get(0),
    )
}

pub fn gone(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Gone>> {
    if !may_miss_one(db, principal)? {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT read.work,
            (SELECT b.title FROM library_copy c JOIN catalog_book b ON b.copy_id=c.id
                WHERE {OF_WORK} AND {NOT_ANOTHERS} ORDER BY c.linked_at, c.id LIMIT 1),
            (SELECT w.name FROM library_copy c JOIN catalog_book b ON b.copy_id=c.id
                JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                    AND w.upstream_chapter=b.upstream_chapter
                WHERE {OF_WORK} AND {NOT_ANOTHERS} ORDER BY c.linked_at, c.id, w.position LIMIT 1),
            (SELECT title FROM offline_access WHERE principal_id=?1 AND work_id=read.work),
            (SELECT fields FROM edition_metadata WHERE edition_id=read.edition)
         FROM (SELECT work, edition, MAX(at) AS at FROM ({READ}) GROUP BY work) read
         WHERE NOT EXISTS (SELECT 1 FROM book_loan WHERE borrower_id=?1 AND book_id=read.work)
            AND EXISTS (SELECT 1 FROM library_copy c WHERE {OF_WORK} AND {NOT_ANOTHERS})
            AND NOT EXISTS (SELECT 1 FROM {LISTED} WHERE {OF_WORK} AND {NOT_ANOTHERS} AND NOT ({GONE}))
         ORDER BY read.at DESC, read.work"
    );
    db.prepare_cached(&sql)?
        .query_map([principal], |row| {
            let (listed, writer): (Option<String>, Option<String>) = (row.get(1)?, row.get(2)?);
            let (kept, fields): (Option<String>, Option<String>) = (row.get(3)?, row.get(4)?);
            let told = || fields.as_deref().and_then(metadata_title);
            Ok(Gone {
                book: row.get(0)?,
                title: listed.or(kept).or_else(told).unwrap_or_default(),
                author: writer.or_else(|| first_creator(fields.as_deref())),
            })
        })?
        .collect()
}
