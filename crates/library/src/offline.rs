mod service;

use std::path::Path;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
pub use wordperch_library_api::offline::{Candidate, DOWN, REFUSALS};

pub const GRACE_SECONDS: i64 = 30 * 24 * 3600;

pub fn confirm(db: &Connection, principal: &str, work: &str, title: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO offline_access(principal_id,work_id,title,confirmed_at) VALUES(?,?,?,?)
            ON CONFLICT(principal_id,work_id) DO UPDATE SET title=excluded.title, confirmed_at=excluded.confirmed_at",
        params![principal, work, title, now],
    )?;
    Ok(())
}

pub fn forget_reader(db: &Connection, principal: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM offline_access WHERE principal_id=?", [principal])?;
    Ok(())
}

pub fn revoke(db: &Connection, principal: &str, work: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM offline_access WHERE principal_id=? AND work_id=?",
        params![principal, work],
    )?;
    Ok(())
}

pub fn title(db: &Connection, principal: &str, work: &str, now: i64) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT title FROM offline_access WHERE principal_id=? AND work_id=? AND confirmed_at>=?",
        params![principal, work, now - GRACE_SECONDS],
        |r| r.get(0),
    )
    .optional()
}

pub fn books(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare_cached(
        "SELECT work_id,title FROM offline_access WHERE principal_id=? AND confirmed_at>=? ORDER BY confirmed_at DESC",
    )?
    .query_map(params![principal, now - GRACE_SECONDS], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

pub fn is_digest(sha: &str) -> bool {
    sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn original(originals: &Path, sha: &str) -> std::path::PathBuf {
    originals.join(format!("{sha}.epub"))
}

fn is_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

pub fn copy(db: &Connection, work: &str, originals: &Path) -> rusqlite::Result<Option<(String, String, String)>> {
    kept_among(db, work, originals, None)
}

pub fn copy_of_reader(
    db: &Connection,
    principal: &str,
    work: &str,
    originals: &Path,
) -> rusqlite::Result<Option<(String, String, String)>> {
    let read = crate::copies::last_read(db, principal, work)?;
    kept_among(db, work, originals, (!read.is_empty()).then_some(&read))
}

fn kept_among(
    db: &Connection,
    work: &str,
    originals: &Path,
    copies: Option<&Vec<String>>,
) -> rusqlite::Result<Option<(String, String, String)>> {
    let mut statement = db.prepare_cached(
        "SELECT e.id,e.source_sha256,e.text_version,(SELECT json_group_array(copy_id) FROM library_copy_edition WHERE edition_id=e.id)
         FROM reading_edition e LEFT JOIN offline_original o ON o.sha256=e.source_sha256
         WHERE e.series_id=? AND o.evicted_at IS NULL ORDER BY (e.text_version = 'wp-pdf-text-1'), e.rowid DESC",
    )?;
    let mut rows = statement.query([work])?;
    while let Some(row) = rows.next()? {
        let sha: String = row.get(1)?;
        let within: String = row.get(3)?;
        let within: Vec<String> = serde_json::from_str(&within).unwrap_or_default();
        let another = copies.is_some_and(|read| !within.is_empty() && !within.iter().any(|copy| read.contains(copy)));
        if !another && is_digest(&sha) && is_file(&original(originals, &sha)) {
            return Ok(Some((row.get(0)?, sha, row.get(2)?)));
        }
    }
    Ok(None)
}

pub fn kept(db: &Connection, sha: &str, bytes: i64, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,?,?,NULL)
            ON CONFLICT(sha256) DO UPDATE SET bytes=excluded.bytes, last_read_at=excluded.last_read_at, evicted_at=NULL",
        params![sha, bytes, now],
    )?;
    Ok(())
}

pub fn read(db: &Connection, sha: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE offline_original SET last_read_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at<?",
        params![now, sha, now - 60],
    )?;
    Ok(())
}

pub fn opened_again(db: &Connection, sha: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE offline_original SET last_read_at=?1 WHERE sha256=?2 AND evicted_at IS NULL AND last_read_at<?1",
        params![now, sha],
    )?;
    Ok(())
}

pub fn held(db: &Connection, sha: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM offline_original WHERE sha256=? AND evicted_at IS NULL)",
        [sha],
        |r| r.get(0),
    )
}

pub fn reconcile(db: &Connection, originals: &Path, now: i64) -> rusqlite::Result<()> {
    let known: std::collections::HashSet<String> = db
        .prepare_cached("SELECT sha256 FROM offline_original WHERE evicted_at IS NULL")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let digests: Vec<String> = db
        .prepare_cached("SELECT DISTINCT source_sha256 FROM reading_edition")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for sha in digests {
        if !is_digest(&sha) {
            continue;
        }
        let file = original(originals, &sha);
        let present = is_file(&file);
        if present && !known.contains(&sha) {
            let bytes = std::fs::metadata(&file).map_or(0, |m| i64::try_from(m.len()).unwrap_or(i64::MAX));
            db.execute(
                "INSERT OR IGNORE INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,?,0,NULL)",
                params![sha, bytes],
            )?;
        }
        if !present && known.contains(&sha) {
            db.execute(
                "UPDATE offline_original SET evicted_at=? WHERE sha256=?",
                params![now, sha],
            )?;
        }
    }
    Ok(())
}

pub fn used(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row_cached(
        "SELECT COALESCE(SUM(bytes),0) FROM offline_original WHERE evicted_at IS NULL",
        [],
        |r| r.get(0),
    )
}

pub fn candidates<S: std::hash::BuildHasher>(
    db: &Connection,
    protected: &std::collections::HashSet<String, S>,
) -> rusqlite::Result<Vec<Candidate>> {
    let all: Vec<Candidate> = db
        .prepare_cached(
            "SELECT sha256,bytes,last_read_at FROM offline_original WHERE evicted_at IS NULL ORDER BY last_read_at, sha256",
        )?
        .query_map([], |r| {
            Ok(Candidate {
                sha256: r.get(0)?,
                bytes: r.get(1)?,
                last_read_at: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(all.into_iter().filter(|c| !protected.contains(&c.sha256)).collect())
}

pub fn evict(db: &Connection, candidate: &Candidate, now: i64) -> rusqlite::Result<bool> {
    Ok(db.execute(
        "UPDATE offline_original SET evicted_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at=?",
        params![now, candidate.sha256, candidate.last_read_at],
    )? == 1)
}
