use std::collections::HashMap;
use std::fs;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _};

use super::export::{Scope, changes, publish, side_by_side};
use super::replay::{Defaults, Replaying, Wins};
use super::{WritesError, WritesSince, books, kinds, query};
use crate::migrate::Migrator;
use crate::store::DATABASE_FILE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    pub written: usize,
    pub brought: usize,
    pub left_out: Vec<String>,
}

pub(crate) struct Written<'a> {
    pub(crate) live: &'a Path,
    pub(crate) snapshot: &'a Path,
    pub(crate) scratch: &'a Path,
    pub(crate) file: &'a Path,
    pub(crate) at: &'a dyn Fn() -> String,
}

pub(crate) fn bring_back(written: &Written<'_>, staged: &Path) -> Result<Brought, WritesError> {
    let before = written.scratch.join(DATABASE_FILE);
    fs::create_dir(written.scratch)?;
    fs::copy(written.snapshot, &before)?;
    let snapshot_schema = query::schema_of(&Connection::open(&before)?, "main")?;
    Migrator::new(written.scratch, written.scratch)
        .run()
        .map_err(|error| WritesError::Check(error.to_string()))?;
    let compared = side_by_side(written.live, &before)?;
    let since = WritesSince {
        format: 1,
        installation: query::single(&compared, "SELECT id FROM main.installation")?,
        snapshot_schema,
        source_schema: query::schema_of(&compared, "main")?,
        exported_at: (written.at)(),
        kinds: changes(&compared, Scope::Everything)?,
    };
    publish(written.file, &since.to_text())?;
    let defaults = defaults(&compared)?;
    drop(compared);
    let count = since
        .kinds
        .iter()
        .map(|(_, changes)| changes.changed.len() + changes.removed.len())
        .sum();
    let kinds: HashMap<String, _> = since
        .kinds
        .into_iter()
        .map(|(name, changes)| (name.to_owned(), changes))
        .collect();
    let mut db = Connection::open(staged)?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.execute("ATTACH DATABASE ?1 AS today", [written.live.to_string_lossy()])?;
    let tx = db.transaction()?;
    books::carry(&tx)?;
    let (brought, _) = Replaying::new(&tx, Wins::Incoming)
        .with_defaults(defaults)
        .run(&kinds)?;
    tx.commit()?;
    db.execute_batch("DETACH DATABASE today")?;
    Ok(Brought {
        written: count,
        brought: brought.brought(),
        left_out: brought.left_out(),
    })
}

fn defaults(db: &Connection) -> Result<Defaults, WritesError> {
    let tables =
        kinds::all().flat_map(|kind| std::iter::once(kind.table).chain(kind.parts.iter().map(|part| part.table)));
    let mut all = Defaults::new();
    for table in tables {
        let written: Vec<(String, String)> = db
            .prepare("SELECT name, dflt_value FROM pragma_table_info(?) WHERE dflt_value IS NOT NULL")?
            .query_map([table], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut usual = Vec::new();
        for (name, words) in written {
            let value: Option<Value> = db
                .query_row(&format!("SELECT {words}"), [], |row| row.get(0))
                .optional()?;
            usual.push((name.clone(), query::json(value.unwrap_or(Value::Null), &name)?));
        }
        all.insert(table, usual);
    }
    Ok(all)
}
