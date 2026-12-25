use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::error::{SchemaError, StoreError};
use crate::history;
use crate::migration::migrations;
use crate::store::{BUSY_TIMEOUT, DATABASE_FILE};

#[derive(Debug)]
pub enum Look {
    Nothing,
    Whole(Connection),
    Damaged,
    Newer,
    Closed,
}

pub fn look(state: &Path) -> Look {
    let file = state.join(DATABASE_FILE);
    if !file.exists() {
        return Look::Nothing;
    }
    match whole(&file) {
        Ok(Some(db)) => Look::Whole(db),
        Ok(None) => Look::Damaged,
        Err(StoreError::Schema(SchemaError::Newer { .. })) => Look::Newer,
        Err(StoreError::Sqlite(error)) if is_damage(&error) => Look::Damaged,
        Err(_) => Look::Closed,
    }
}

fn is_damage(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

fn whole(file: &Path) -> Result<Option<Connection>, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(file, flags)?;
    db.busy_timeout(BUSY_TIMEOUT)?;
    let said: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if said != "ok" {
        return Ok(None);
    }
    history::openable(&history::history(&db)?.unwrap_or_default(), migrations())?;
    Ok(Some(db))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn migrated() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        crate::migrate(folder.path(), folder.path()).unwrap();
        folder
    }

    #[test]
    fn a_database_is_told_apart_from_a_damaged_and_a_newer_one() {
        let folder = migrated();
        let file = folder.path().join(DATABASE_FILE);
        assert!(matches!(look(folder.path()), Look::Whole(_)));
        assert!(matches!(look(&folder.path().join("elsewhere")), Look::Nothing));
        let db = Connection::open(&file).unwrap();
        db.execute(
            "UPDATE flyway_schema_history SET version='9999' WHERE installed_rank=(SELECT max(installed_rank) FROM flyway_schema_history)",
            [],
        )
        .unwrap();
        drop(db);
        assert!(matches!(look(folder.path()), Look::Newer));
        fs::write(&file, "x".repeat(8192)).unwrap();
        assert!(matches!(look(folder.path()), Look::Damaged));
    }

    #[test]
    fn looking_changes_nothing() {
        let folder = migrated();
        let file = folder.path().join(DATABASE_FILE);
        let before = fs::read(&file).unwrap();
        assert!(matches!(look(folder.path()), Look::Whole(_)));
        assert!(fs::read(&file).unwrap() == before);
    }
}
