use std::path::Path;

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};

use crate::snapshot::SnapshotError;

const SOON: i64 = 600;

const COMPARED: [(&str, &str); 25] = [
    ("readers", "library_reader"),
    ("accounts", "reader_account"),
    ("admins", "admin_account"),
    ("passkeys", "reader_passkey"),
    ("signed-in devices", "reader_session"),
    ("signed-in admins", "admin_session"),
    ("paired TVs", "display_device"),
    ("devices with alerts", "push_device"),
    ("API keys", "api_key"),
    ("reading app passwords", "reading_app_password"),
    ("library connections", "library_connection"),
    ("books", "library_series"),
    ("editions", "reading_edition"),
    ("added books", "added_book"),
    ("reading places", "reading_checkpoint"),
    ("bookmarks", "reader_bookmark"),
    ("notes and highlights", "reader_note"),
    ("notebook pages", "notebook_page"),
    ("ratings", "reader_book_rating"),
    ("finished books", "reader_finish_event"),
    ("conversations", "ai_thread"),
    ("plugins", "plugin_installation"),
    ("plugin data", "plugin_storage"),
    ("reader settings", "reader_preference"),
    ("server settings", "server_setting"),
];

const LEFT: [(&str, &str); 7] = [
    ("new readers", "library_reader"),
    ("new books", "library_series"),
    ("conversations", "ai_thread"),
    ("messages", "ai_message"),
    ("notebook pages", "notebook_page"),
    ("library connections", "library_connection"),
    ("plugins", "plugin_installation"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub what: &'static str,
    pub before: u64,
    pub missing: u64,
}

fn both(live: &Path, earlier: &Path) -> Result<Connection, SnapshotError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(live, flags)?;
    db.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    db.execute("ATTACH DATABASE ?1 AS earlier", [earlier.to_string_lossy()])?;
    Ok(db)
}

fn columns(db: &Connection, schema: &str, table: &str) -> rusqlite::Result<Vec<(String, bool)>> {
    db.prepare("SELECT name,pk FROM pragma_table_info(?1,?2)")?
        .query_map([table, schema], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? > 0)))?
        .collect()
}

fn without(db: &Connection, table: &str, from: &str, other: &str) -> Result<Option<(u64, u64)>, SnapshotError> {
    let held = columns(db, from, table)?;
    let there = columns(db, other, table)?;
    if held.is_empty() {
        return Ok(None);
    }
    let whole = !held.iter().any(|(_, key)| *key);
    let same: Vec<String> = held
        .iter()
        .filter(|(_, key)| *key || whole)
        .map(|(name, _)| format!("o.{name} IS f.{name}"))
        .collect();
    let ends = held.iter().find(|(name, _)| name == "expiry" || name == "expires_at");
    let lasting = ends.map_or_else(|| "1".to_owned(), |(name, _)| format!("f.{name}>unixepoch()+{SOON}"));
    let gone = if there.is_empty() {
        "1".to_owned()
    } else {
        format!(
            "NOT EXISTS(SELECT 1 FROM {other}.{table} o WHERE {})",
            same.join(" AND ")
        )
    };
    let asked = format!("SELECT count(*),coalesce(sum({gone}),0) FROM {from}.{table} f WHERE {lasting}");
    let counted: (i64, i64) = db.query_row(&asked, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let whole_number = |count: i64| u64::try_from(count).unwrap_or(0);
    Ok(Some((whole_number(counted.0), whole_number(counted.1))))
}

pub fn kept(live: &Path, earlier: &Path) -> Result<Vec<Compared>, SnapshotError> {
    let db = both(live, earlier)?;
    let mut found = Vec::new();
    for (what, table) in COMPARED {
        if let Some((before, missing)) = without(&db, table, "earlier", "main")? {
            found.push(Compared { what, before, missing });
        }
    }
    Ok(found)
}

pub fn added(live: &Path, earlier: &Path) -> Result<Vec<(&'static str, u64)>, SnapshotError> {
    let db = both(live, earlier)?;
    let mut found = Vec::new();
    for (what, table) in LEFT {
        if let Some((_, new)) = without(&db, table, "main", "earlier")?
            && new > 0
        {
            found.push((what, new));
        }
    }
    Ok(found)
}

pub fn settle(database: &Path) -> Result<(), SnapshotError> {
    crate::replace::one_file(database).map_err(|error| SnapshotError::Sqlite(error.to_string()))?;
    crate::snapshot::inspect(database).map(drop)
}

pub fn copy_live(from: &Path, to: &Path) -> Result<(), SnapshotError> {
    let source = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    source.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    crate::replace::write_private(to, b"")?;
    let mut copy = Connection::open_with_flags(to, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    match Backup::new(&source, &mut copy)?.step(-1)? {
        StepResult::Done => {}
        StepResult::More | StepResult::Busy | StepResult::Locked | _ => {
            return Err(SnapshotError::Check("The database is too busy to copy."));
        }
    }
    copy.close().map_err(|(_, error)| error)?;
    settle(to)
}
