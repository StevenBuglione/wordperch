use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::checkpoint::Checkpoint;
use wordperch_store::{CachedReads as _, Result};

const AT_THE_END: i64 = 99;

const EDITIONS: &str = "(e.series_id=?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))";

pub fn began(db: &Connection, user: &str, edition: &str) -> Result<i32> {
    Ok(db
        .query_row_cached(
            "SELECT revision FROM reading_start WHERE principal_id=? AND edition_id=?",
            [user, edition],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

pub fn begun_at(db: &Connection, user: &str, book: &str) -> rusqlite::Result<Option<i64>> {
    db.query_row_cached(
        &format!(
            "SELECT MAX(s.at) FROM reading_start s JOIN reading_edition e ON e.id=s.edition_id
             WHERE s.principal_id=?1 AND {EDITIONS}"
        ),
        [user, book],
        |r| r.get(0),
    )
}

pub(crate) fn begin(db: &Connection, user: &str, edition: &str, revision: i32) -> Result<()> {
    if let Some(book) = whole_book(db, edition)? {
        begin_after(db, user, &book, edition)?;
    }
    db.execute(
        "INSERT INTO reading_start(principal_id,edition_id,revision,at)
         VALUES(?,?,?,CAST(strftime('%s','now') AS INTEGER))
         ON CONFLICT(principal_id,edition_id) DO UPDATE SET revision=excluded.revision,at=excluded.at",
        params![user, edition, revision],
    )?;
    Ok(())
}

fn whole_book(db: &Connection, edition: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT COALESCE(a.work_id,e.series_id) FROM reading_edition e LEFT JOIN work_alias a ON a.alias=e.series_id
             WHERE e.id=?",
            [edition],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn begin_after(db: &Connection, user: &str, book: &str, except: &str) -> rusqlite::Result<()> {
    db.execute(
        &format!(
            "INSERT INTO reading_start(principal_id,edition_id,revision,at)
             SELECT ?1,e.id,MIN(MAX(COALESCE(c.revision,0),COALESCE(s.revision,0)),2147483646)+1,
                CAST(strftime('%s','now') AS INTEGER)
             FROM reading_edition e
             LEFT JOIN reading_checkpoint c ON c.edition_id=e.id AND c.principal_id=?1
             LEFT JOIN reading_start s ON s.edition_id=e.id AND s.principal_id=?1
             WHERE {EDITIONS} AND e.id<>?3
             ON CONFLICT(principal_id,edition_id) DO UPDATE SET revision=excluded.revision,at=excluded.at"
        ),
        [user, book, except],
    )?;
    Ok(())
}

pub(crate) fn starts_again(
    db: &Connection,
    edition: &str,
    current: Option<&Checkpoint>,
    (href, offset): (&str, i32),
) -> Result<bool> {
    let Some(current) = current else {
        return Ok(false);
    };
    if offset != 0 || (current.href == href && current.offset == 0) {
        return Ok(false);
    }
    let sections: Vec<(String, i64)> = db
        .prepare_cached("SELECT href,COALESCE(LENGTH(text),0) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if sections.first().is_none_or(|(first, _)| first != href) {
        return Ok(false);
    }
    let whole: i64 = sections.iter().map(|(_, length)| length).sum();
    let read: i64 = sections
        .iter()
        .take_while(|(section, _)| *section != current.href)
        .map(|(_, length)| length)
        .sum();
    let at = read + i64::from(current.offset);
    Ok(whole > 0 && at * 100 >= whole * AT_THE_END)
}
