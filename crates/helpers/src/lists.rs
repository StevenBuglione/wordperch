use std::collections::BTreeSet;

use rusqlite::{Connection, params};
use wordperch_creations_api::library::Row;
use wordperch_creations_api::run::{Before, Kept, Swapped};
use wordperch_store::Result;

use crate::keeping::broken;
use crate::stored;

pub(crate) fn kept(db: &Connection, helper: &str) -> Result<Kept> {
    let mut found =
        db.prepare_cached("SELECT list, value FROM helper_row WHERE helper_id=? ORDER BY list, position")?;
    let all = found.query_map([helper], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    let mut kept = Kept::new();
    for found in all {
        let (list, value) = found?;
        let row = stored::read_row(&value).ok_or_else(broken)?;
        kept.entry(list).or_default().push(row);
    }
    Ok(kept)
}

pub(crate) fn write(db: &Connection, helper: &str, principal: &str, list: &str, rows: &[Row]) -> Result<()> {
    db.execute("DELETE FROM helper_row WHERE helper_id=? AND list=?", [helper, list])?;
    let mut insert = db.prepare_cached(
        "INSERT INTO helper_row(helper_id, principal_id, list, position, book_id, value) VALUES(?, ?, ?, ?, ?, ?)",
    )?;
    for (position, row) in (0_i64..).zip(rows) {
        insert.execute(params![
            helper,
            principal,
            list,
            position,
            stored::book(row),
            stored::row(row)
        ])?;
    }
    Ok(())
}

pub(crate) fn write_changed(
    db: &Connection,
    helper: &str,
    principal: &str,
    kept: &Kept,
    changed: &BTreeSet<String>,
) -> Result<()> {
    for list in changed {
        let rows = kept.get(list).map_or(&[][..], Vec::as_slice);
        write(db, helper, principal, list, rows)?;
    }
    Ok(())
}

pub(crate) fn remember(db: &Connection, run: &str, principal: &str, before: &Before) -> Result<()> {
    let mut insert = db.prepare_cached(
        "INSERT INTO helper_run_row(run_id, principal_id, position, list, book_id, before, after)
         VALUES(?, ?, ?, ?, ?, ?, ?)",
    )?;
    for (position, swapped) in (0_i64..).zip(&before.rows) {
        let book = swapped
            .after
            .as_ref()
            .or(swapped.before.as_ref())
            .and_then(stored::book);
        insert.execute(params![
            run,
            principal,
            position,
            swapped.list,
            book,
            swapped.before.as_ref().map(stored::row),
            swapped.after.as_ref().map(stored::row)
        ])?;
    }
    Ok(())
}

pub(crate) fn remembered(db: &Connection, run: &str) -> Result<Before> {
    let mut found =
        db.prepare_cached("SELECT list, before, after FROM helper_run_row WHERE run_id=? ORDER BY position")?;
    let all = found.query_map([run], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    let read = |text: Option<String>| match text {
        Some(text) => stored::read_row(&text).map(Some).ok_or_else(broken),
        None => Ok(None),
    };
    let mut before = Before::default();
    for found in all {
        let (list, old, new) = found?;
        before.rows.push(Swapped {
            list,
            before: read(old)?,
            after: read(new)?,
        });
    }
    Ok(before)
}
