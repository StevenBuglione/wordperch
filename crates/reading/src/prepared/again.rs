use rusqlite::{Connection, params};
use wordperch_store::{CachedReads as _, Result};

use super::{last_place, own_place};

pub fn settled(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<bool> {
    let nothing_elsewhere: bool = db.query_row_cached(
        "WITH names(id) AS (SELECT ?2 UNION SELECT alias FROM work_alias WHERE work_id=?2)
         SELECT EXISTS(SELECT 1 FROM reader_open_edition WHERE principal_id=?1 AND book_id=?2 AND edition_id=?3)
            AND NOT EXISTS(SELECT 1 FROM reader_note WHERE principal_id=?1 AND book_id IN names
                AND (edition_id<>?3 OR placement IS NOT NULL))
            AND NOT EXISTS(SELECT 1 FROM reader_bookmark WHERE principal_id=?1 AND book_id IN names AND edition_id<>?3)
            AND NOT EXISTS(SELECT 1 FROM reader_music WHERE principal_id=?1 AND book_id IN names
                AND edition_id NOT IN ('', ?3))
            AND NOT EXISTS(SELECT 1 FROM confirmed_reading_range c JOIN reading_edition e ON e.id=c.edition_id
                WHERE c.principal_id=?1 AND c.edition_id<>?3 AND e.series_id IN names)",
        params![principal, book, edition],
        |r| r.get(0),
    )?;
    if !nothing_elsewhere {
        return Ok(false);
    }
    let own = own_place(db, principal, edition)?;
    if own.as_ref().is_some_and(|own| own.section_only) {
        return Ok(false);
    }
    let last = last_place(db, principal, book, edition)?;
    Ok(last.is_none_or(|last| own.is_some_and(|own| last.section_only || last.saved_at <= own.saved_at)))
}

pub fn opened_again(db: &Connection, principal: &str, book: &str, edition: &str, now: i64) -> Result<()> {
    db.execute(
        "UPDATE reader_open_edition SET opened_at=?4
         WHERE principal_id=?1 AND book_id=?2 AND edition_id=?3 AND opened_at<?4",
        params![principal, book, edition, now],
    )?;
    Ok(())
}
