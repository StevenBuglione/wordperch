use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::kinds::{self, BEFORE, Kind, Part};
use super::query::{columns_of, joined, rows, schema_of, single};
use super::{Changes, Row, WritesError, WritesSince, check, replay};
use crate::migrate::normalized;
use crate::snapshot::{self, is_regular};
use crate::store::DATABASE_FILE;

fn snapshot_database(snapshot: &Path) -> Result<PathBuf, WritesError> {
    let household = snapshot.join("data/state").join(DATABASE_FILE);
    if is_regular(&snapshot.join(DATABASE_FILE)) {
        snapshot::verify(snapshot)?;
        Ok(snapshot.join(DATABASE_FILE))
    } else if is_regular(&household) {
        Ok(household)
    } else if is_regular(snapshot) {
        Ok(snapshot.to_owned())
    } else {
        Err(WritesError::Check(
            "Name a snapshot folder or its database file.".into(),
        ))
    }
}

pub fn export_since(
    state: &Path,
    snapshot: &Path,
    destination: &Path,
    exported_at: &dyn Fn() -> String,
) -> Result<WritesSince, WritesError> {
    let target = normalized(&std::path::absolute(destination)?);
    check(
        fs::symlink_metadata(&target).is_err(),
        "Choose a new file for the writes.",
    )?;
    let live = state.join(DATABASE_FILE);
    check(
        is_regular(&live),
        format!("No WordPerch database in {}.", state.display()),
    )?;
    let earlier = std::path::absolute(snapshot_database(snapshot)?)?;
    let writes = read_writes(&live, &earlier, exported_at)?;
    publish(&target, &writes.to_text())?;
    Ok(writes)
}

fn read_writes(live: &Path, earlier: &Path, exported_at: &dyn Fn() -> String) -> Result<WritesSince, WritesError> {
    let db = side_by_side(live, earlier)?;
    let installation = single(&db, "SELECT id FROM main.installation")?;
    Ok(WritesSince {
        format: 1,
        installation,
        snapshot_schema: schema_of(&db, "snap")?,
        source_schema: schema_of(&db, "main")?,
        exported_at: exported_at(),
        kinds: changes(&db, Scope::Compared)?,
    })
}

pub(super) fn side_by_side(live: &Path, earlier: &Path) -> Result<Connection, WritesError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(live, flags)?;
    db.execute_batch("PRAGMA query_only=ON")?;
    db.execute("ATTACH DATABASE ?1 AS snap", [earlier.to_string_lossy()])?;
    for (schema, side) in [("main", "server"), ("snap", "snapshot")] {
        check(
            single(&db, &format!("PRAGMA {schema}.integrity_check"))? == "ok",
            format!("SQLite integrity check failed for the {side}."),
        )?;
    }
    check(
        single(&db, "SELECT id FROM main.installation")? == single(&db, "SELECT id FROM snap.installation")?,
        "The snapshot belongs to another installation.",
    )?;
    Ok(db)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Compared,
    Everything,
}

pub(super) fn changes(db: &Connection, scope: Scope) -> Result<Vec<(&'static str, Changes)>, WritesError> {
    let mut found = Vec::new();
    let mut look = |kind: &'static Kind| -> Result<(), WritesError> {
        if let Some(changes) = changes_since(db, kind, scope)? {
            found.push((kind.name, changes));
        }
        Ok(())
    };
    match scope {
        Scope::Compared => kinds::compared().try_for_each(&mut look)?,
        Scope::Everything => kinds::all().try_for_each(&mut look)?,
    }
    Ok(found)
}

pub(super) fn publish(target: &Path, text: &str) -> Result<(), WritesError> {
    let parent = target.parent().unwrap_or(Path::new("/"));
    let (staging, mut file) = loop {
        let mut number = [0u8; 8];
        getrandom::fill(&mut number).map_err(|e| io::Error::other(e.to_string()))?;
        let staging = parent.join(format!(".wordperch-writes-{}.json", u64::from_le_bytes(number)));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staging)
        {
            Ok(file) => break (staging, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    };
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| fs::rename(&staging, target));
    if written.is_err() {
        drop(fs::remove_file(&staging));
    }
    Ok(written?)
}

fn changes_since(db: &Connection, kind: &Kind, scope: Scope) -> Result<Option<Changes>, WritesError> {
    let live = columns_of(db, "main", kind.table)?;
    if live.is_empty() {
        return Ok(None);
    }
    let everything = scope == Scope::Everything;
    let mut columns = kind.carried(&live);
    if !everything {
        columns.retain(|name| !kind.uncompared.contains(&name.as_str()));
    }
    let earlier = columns_of(db, "snap", kind.table)?;
    let mut shared = both(&columns, &earlier);
    shared.retain(|name| !kind.follows.contains(&name.as_str()));
    let (table, only) = (kind.table, kind.only);
    let list = joined(&columns, ", ", |c| format!("l.{c} AS {c}"));
    let mut changed = if earlier.is_empty() {
        rows(db, &format!("SELECT {list} FROM main.{table} l WHERE {only}"), &[])?
    } else {
        let mut differs = vec![format!(
            "NOT EXISTS (SELECT 1 FROM snap.{table} s WHERE {})",
            same(&shared)
        )];
        if everything {
            for part in kind.parts {
                differs.extend(part_differs(db, part)?);
            }
        }
        rows(
            db,
            &format!(
                "SELECT {list} FROM main.{table} l WHERE ({only}) AND ({})",
                differs.join(" OR ")
            ),
            &[],
        )?
    };
    if everything {
        for row in &mut changed {
            add_parts(db, kind, row)?;
            add_what_it_was(db, kind, row)?;
        }
    }
    let gone = if earlier.is_empty() || !(kind.removable || everything && kind.is_whole()) {
        Vec::new()
    } else {
        rows(
            db,
            &format!(
                "SELECT {} FROM snap.{table} s WHERE ({only}) AND NOT EXISTS (SELECT 1 FROM main.{table} l WHERE {})",
                joined(&shared, ", ", |c| format!("s.{c} AS {c}")),
                joined(kind.key, " AND ", |c| format!("l.{c} IS s.{c}")),
            ),
            &[],
        )?
    };
    Ok(Some(Changes { changed, removed: gone }))
}

fn add_what_it_was(db: &Connection, kind: &Kind, row: &mut Row) -> Result<(), WritesError> {
    if kind.newer.is_empty() {
        return Ok(());
    }
    let sql = format!(
        "SELECT {} FROM snap.{} WHERE {}",
        kind.order(),
        kind.table,
        joined(kind.key, " AND ", |c| format!("{c} IS ?"))
    );
    let values = replay::bound(replay::key_of(kind.key, row)?)?;
    let given: Vec<&dyn rusqlite::ToSql> = values.iter().map(|value| -> &dyn rusqlite::ToSql { value }).collect();
    if let Some(before) = rows(db, &sql, &given)?.pop() {
        row.insert(BEFORE.to_owned(), before.into_iter().map(|(_, value)| value).collect());
    }
    Ok(())
}

fn both(columns: &[String], other: &[String]) -> Vec<String> {
    columns.iter().filter(|name| other.contains(name)).cloned().collect()
}

fn same<S: AsRef<str>>(columns: &[S]) -> String {
    joined(columns, " AND ", |c| format!("s.{c} IS l.{c}"))
}

fn part_differs(db: &Connection, part: &Part) -> Result<Vec<String>, WritesError> {
    let live = columns_of(db, "main", part.table)?;
    if live.is_empty() {
        return Ok(Vec::new());
    }
    let (table, of) = (part.table, part.of);
    let earlier = columns_of(db, "snap", table)?;
    if earlier.is_empty() {
        return Ok(vec![format!("l.id IN (SELECT {of} FROM main.{table})")]);
    }
    let shared = both(&part.carried(&live), &earlier);
    Ok(vec![
        format!(
            "l.id IN (SELECT l.{of} FROM main.{table} l WHERE NOT EXISTS (SELECT 1 FROM snap.{table} s WHERE {}))",
            same(&shared)
        ),
        format!(
            "l.id IN (SELECT s.{of} FROM snap.{table} s WHERE NOT EXISTS (SELECT 1 FROM main.{table} l WHERE {}))",
            same(part.key)
        ),
    ])
}

pub(super) fn add_parts(db: &Connection, kind: &Kind, row: &mut Row) -> Result<(), WritesError> {
    for part in kind.parts {
        let held = part.carried(&columns_of(db, "main", part.table)?);
        if held.is_empty() {
            continue;
        }
        let owner = row.get("id").and_then(serde_json::Value::as_str).unwrap_or_default();
        let sql = format!(
            "SELECT {} FROM main.{} WHERE {} IS ?1",
            held.join(", "),
            part.table,
            part.of
        );
        let found = rows(db, &sql, &[&owner])?;
        row.insert(part.label(), found.into_iter().map(serde_json::Value::Object).collect());
    }
    Ok(())
}
