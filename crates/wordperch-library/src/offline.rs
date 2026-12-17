//! Reading while the library is down (Kotlin `library/OfflineCopies.kt`, #93): which books each reader may still open.
//! A book the library confirmed a reader may read stays readable for [`GRACE_SECONDS`] while it can't be asked.
//! Keeping the originals themselves (`offline_original`) belongs to the book formats and is not here.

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
