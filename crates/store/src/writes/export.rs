use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::kinds::{KINDS, Kind};
use super::query::{columns_of, joined, rows, schema_of, single};
use super::{Changes, WritesError, WritesSince, check};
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
    let installation = single(&db, "SELECT id FROM main.installation")?;
    check(
        installation == single(&db, "SELECT id FROM snap.installation")?,
        "The snapshot belongs to another installation.",
    )?;
    let snapshot_schema = schema_of(&db, "snap")?;
    let source_schema = schema_of(&db, "main")?;
    let exported_at = exported_at();
    let mut kinds = Vec::new();
    for kind in &KINDS {
        if let Some(changes) = changes_since(&db, kind)? {
            kinds.push((kind.name, changes));
        }
    }
    Ok(WritesSince {
        format: 1,
        installation,
        snapshot_schema,
        source_schema,
        exported_at,
        kinds,
    })
}

fn publish(target: &Path, text: &str) -> Result<(), WritesError> {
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

fn changes_since(db: &Connection, kind: &Kind) -> Result<Option<Changes>, WritesError> {
    let live = columns_of(db, "main", kind.table)?;
    if live.is_empty() {
        return Ok(None);
    }
    let columns: Vec<&str> = kind
        .key
        .iter()
        .chain(kind.columns)
        .copied()
        .filter(|c| live.contains(*c))
        .collect();
    let earlier = columns_of(db, "snap", kind.table)?;
    let shared: Vec<&str> = columns.iter().copied().filter(|c| earlier.contains(*c)).collect();
    let table = kind.table;
    let changed = if earlier.is_empty() {
        rows(db, &format!("SELECT {} FROM main.{table}", columns.join(", ")))?
    } else {
        rows(
            db,
            &format!(
                "SELECT {} FROM main.{table} l WHERE NOT EXISTS (SELECT 1 FROM snap.{table} s WHERE {})",
                joined(&columns, ", ", |c| format!("l.{c} AS {c}")),
                joined(&shared, " AND ", |c| format!("s.{c} IS l.{c}")),
            ),
        )?
    };
    let removed = if !kind.removable || earlier.is_empty() {
        Vec::new()
    } else {
        rows(
            db,
            &format!(
                "SELECT {} FROM snap.{table} s WHERE NOT EXISTS (SELECT 1 FROM main.{table} l WHERE {})",
                joined(&shared, ", ", |c| format!("s.{c} AS {c}")),
                joined(kind.key, " AND ", |c| format!("l.{c} IS s.{c}")),
            ),
        )?
    };
    Ok(Some(Changes { changed, removed }))
}
