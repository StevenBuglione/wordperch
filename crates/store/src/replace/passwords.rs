use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _};

use crate::snapshot::{SnapshotError, open_immutable};
use crate::store::DATABASE_FILE;

pub fn differing_passwords(current: &Connection, backup: &Path) -> Result<Vec<String>, SnapshotError> {
    let then = open_immutable(&backup.join(DATABASE_FILE))?;
    Ok(differing(current, &then)?)
}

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

fn hashes(db: &Connection) -> rusqlite::Result<BTreeMap<String, String>> {
    let known = db
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE type='table' AND name='reader_account'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !known {
        return Ok(BTreeMap::new());
    }
    db.prepare("SELECT principal_id,password_hash FROM reader_account")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}
