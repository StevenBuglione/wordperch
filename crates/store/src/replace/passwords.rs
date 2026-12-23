use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension as _};

pub(super) fn differing(current: &Connection, then: &Connection) -> rusqlite::Result<Vec<String>> {
    let earlier = hashes(then)?;
    let readers: BTreeSet<String> = then
        .prepare("SELECT id FROM library_reader")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut names: Vec<String> = current
        .prepare(
            "SELECT r.id,r.name,a.password_hash FROM reader_account a JOIN library_reader r ON r.id=a.principal_id
             ORDER BY r.name COLLATE NOCASE,r.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<Vec<(String, String, String)>>>()?
        .into_iter()
        .filter(|(id, _, hash)| readers.contains(id) && earlier.get(id) != Some(hash))
        .map(|(_, name, _)| name)
        .collect();
    names.dedup();
    Ok(names)
}

pub(super) fn has_table(db: &Connection, name: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?",
            [name],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn hashes(db: &Connection) -> rusqlite::Result<BTreeMap<String, String>> {
    if !has_table(db, "reader_account")? {
        return Ok(BTreeMap::new());
    }
    db.prepare("SELECT principal_id,password_hash FROM reader_account")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}
