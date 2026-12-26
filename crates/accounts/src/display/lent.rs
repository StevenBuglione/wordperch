use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::CachedReads as _;

use super::failure;
use crate::Result;

pub fn lend_ai(tx: &Transaction<'_>, principal: &str, id: &str, on: bool, now: i64) -> Result<()> {
    let changed = tx.execute(
        "UPDATE display_device SET own_ai=? WHERE id=? AND principal_id=? AND expires_at>?",
        params![on, id, principal, now],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(failure("display_not_found"))
    }
}

pub fn lends_ai(db: &Connection, id: &str) -> Result<Option<bool>> {
    Ok(db
        .query_row_cached("SELECT own_ai FROM display_device WHERE id=?", [id], |row| row.get(0))
        .optional()?)
}

pub fn lending_ai(db: &Connection, principal: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT id FROM display_device WHERE principal_id=? AND own_ai=1")?
        .query_map([principal], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
