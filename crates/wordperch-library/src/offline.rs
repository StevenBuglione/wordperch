//! Reading while the library is down (Kotlin `library/OfflineCopies.kt`, #93): which books each reader may still open.
//! A book the library confirmed a reader may read stays readable for [`GRACE_SECONDS`] while it can't be asked.
//! The originals kept for them (`offline_original`) stay under the owner's size cap: the least recently read go first.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _, params};

/// How long a book stays readable without the library confirming the reader may still read it.
pub const GRACE_SECONDS: i64 = 30 * 24 * 3600;

/// The library didn't answer at all (`OfflineCopies.DOWN`); anything else it says is an answer.
pub const DOWN: [&str; 2] = ["upstream_unavailable", "upstream_dns_error"];

/// Refusals the library gave for one reader and one book (`OfflineCopies.REFUSALS`): that reader's offline access to it
/// ends.
pub const REFUSALS: [&str; 2] = ["book_not_found", "download_denied"];

/// The library confirmed `principal` may read `work`, called `title`, at `now`.
pub fn confirm(db: &Connection, principal: &str, work: &str, title: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO offline_access(principal_id,work_id,title,confirmed_at) VALUES(?,?,?,?)
            ON CONFLICT(principal_id,work_id) DO UPDATE SET title=excluded.title, confirmed_at=excluded.confirmed_at",
        params![principal, work, title, now],
    )?;
    Ok(())
}

/// `principal` may no longer read `work` offline.
pub fn revoke(db: &Connection, principal: &str, work: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM offline_access WHERE principal_id=? AND work_id=?",
        params![principal, work],
    )?;
    Ok(())
}

/// The book's title when `principal` may still read it offline.
pub fn title(db: &Connection, principal: &str, work: &str, now: i64) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT title FROM offline_access WHERE principal_id=? AND work_id=? AND confirmed_at>=?",
        params![principal, work, now - GRACE_SECONDS],
        |r| r.get(0),
    )
    .optional()
}

/// Every book `principal` may still read offline, most recently confirmed first, as (work, title).
pub fn books(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare(
        "SELECT work_id,title FROM offline_access WHERE principal_id=? AND confirmed_at>=? ORDER BY confirmed_at DESC",
    )?
    .query_map(params![principal, now - GRACE_SECONDS], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

/// Whether `sha` names an original by its lowercase hex SHA-256 (`DIGEST`).
pub fn is_digest(sha: &str) -> bool {
    sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Where the original `sha` is kept under `originals`: every original keeps the `.epub` name backups look for.
pub fn original(originals: &Path, sha: &str) -> std::path::PathBuf {
    originals.join(format!("{sha}.epub"))
}

fn is_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

/// The newest prepared copy of `work` whose original is still on disk, as (edition, digest, text version): one this
/// server reads the pages of before a `wp-pdf-text-1` edition, whose pages only the Kotlin server reads (#266).
pub fn copy(db: &Connection, work: &str, originals: &Path) -> rusqlite::Result<Option<(String, String, String)>> {
    let mut statement = db.prepare(
        "SELECT e.id,e.source_sha256,e.text_version FROM reading_edition e
         LEFT JOIN offline_original o ON o.sha256=e.source_sha256
         WHERE e.series_id=? AND o.evicted_at IS NULL ORDER BY (e.text_version = 'wp-pdf-text-1'), e.rowid DESC",
    )?;
    let mut rows = statement.query([work])?;
    while let Some(row) = rows.next()? {
        let sha: String = row.get(1)?;
        if is_digest(&sha) && is_file(&original(originals, &sha)) {
            return Ok(Some((row.get(0)?, sha, row.get(2)?)));
        }
    }
    Ok(None)
}

/// An original was just put in place, or read: it counts toward the cap and is the last to go (`kept`).
pub fn kept(db: &Connection, sha: &str, bytes: i64, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,?,?,NULL)
            ON CONFLICT(sha256) DO UPDATE SET bytes=excluded.bytes, last_read_at=excluded.last_read_at, evicted_at=NULL",
        params![sha, bytes, now],
    )?;
    Ok(())
}

/// A kept original was read again; written at most once a minute per original (`read`).
pub fn read(db: &Connection, sha: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE offline_original SET last_read_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at<?",
        params![now, sha, now - 60],
    )?;
    Ok(())
}

/// Gives every original on disk without a row a row, as the least recently read, and marks rows whose file went
/// missing evicted, so the cap and backups agree with the disk (`reconcile`).
pub fn reconcile(db: &Connection, originals: &Path, now: i64) -> rusqlite::Result<()> {
    let known: std::collections::HashSet<String> = db
        .prepare("SELECT sha256 FROM offline_original WHERE evicted_at IS NULL")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let digests: Vec<String> = db
        .prepare("SELECT DISTINCT source_sha256 FROM reading_edition")?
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

/// Bytes of the originals kept on disk (`used`).
pub fn used(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT COALESCE(SUM(bytes),0) FROM offline_original WHERE evicted_at IS NULL",
        [],
        |r| r.get(0),
    )
}

/// An original that may go (`Candidate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub sha256: String,
    pub bytes: i64,
    pub last_read_at: i64,
}

/// Originals that may go, least recently read first; none in `protected` (`candidates`).
pub fn candidates<S: std::hash::BuildHasher>(
    db: &Connection,
    protected: &std::collections::HashSet<String, S>,
) -> rusqlite::Result<Vec<Candidate>> {
    let all: Vec<Candidate> = db
        .prepare(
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

/// Marks `candidate` evicted unless it was read again since it was chosen; true when it was marked (`evict`).
pub fn evict(db: &Connection, candidate: &Candidate, now: i64) -> rusqlite::Result<bool> {
    Ok(db.execute(
        "UPDATE offline_original SET evicted_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at=?",
        params![now, candidate.sha256, candidate.last_read_at],
    )? == 1)
}
