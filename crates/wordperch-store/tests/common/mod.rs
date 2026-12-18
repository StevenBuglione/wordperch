//! Shared by the integration tests: the Kotlin fixtures and a database migrated the way Flyway does it.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use serde::Deserialize;
use wordperch_store::{DATABASE_FILE, migrations};

/// One row of `tests/fixtures/store/flyway-history.json`, as Flyway wrote it for the Kotlin store.
#[derive(Debug, Deserialize)]
pub(crate) struct HistoryRow {
    pub(crate) installed_rank: i64,
    pub(crate) version: Option<String>,
    pub(crate) description: String,
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) script: String,
    pub(crate) checksum: Option<i32>,
    pub(crate) success: bool,
}

#[derive(Deserialize)]
struct History {
    rows: Vec<HistoryRow>,
}

pub(crate) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/store")
}

pub(crate) fn history() -> Vec<HistoryRow> {
    let text = std::fs::read_to_string(fixtures().join("flyway-history.json")).unwrap();
    serde_json::from_str::<History>(&text).unwrap().rows
}

/// Flyway's history table for SQLite, as `tests/fixtures/store/flyway-table.json` records it.
pub(crate) const HISTORY_TABLE: &str = r#"
CREATE TABLE "flyway_schema_history" (
    "installed_rank" INT NOT NULL PRIMARY KEY,
    "version" VARCHAR(50),
    "description" VARCHAR(200) NOT NULL,
    "type" VARCHAR(20) NOT NULL,
    "script" VARCHAR(1000) NOT NULL,
    "checksum" INT,
    "installed_by" VARCHAR(100) NOT NULL,
    "installed_on" TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f','now')),
    "execution_time" INT NOT NULL,
    "success" BOOLEAN NOT NULL
);
CREATE INDEX "flyway_schema_history_s_idx" ON "flyway_schema_history" ("success");
"#;

/// A database in `dir` with the first `count` embedded migrations run in order, as Flyway runs them (inside a
/// transaction unless `executeInTransaction=false`), and the matching history rows copied from the Kotlin fixture.
pub(crate) fn migrated(dir: &Path, count: usize) -> PathBuf {
    let path = dir.join(DATABASE_FILE);
    let mut db = Connection::open(&path).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db.execute_batch(HISTORY_TABLE).unwrap();
    let rows = history();
    for (migration, row) in migrations().iter().zip(&rows).take(count) {
        apply(&mut db, migration, row);
    }
    path
}

/// Runs one migration as Flyway runs it and records it in the history, as `row` of the Kotlin fixture says.
pub(crate) fn apply(db: &mut Connection, migration: &wordperch_store::Migration, row: &HistoryRow) {
    assert_eq!(
        migration.script, row.script,
        "the fixture lists the migrations in order"
    );
    if migration.transactional {
        let tx = db.transaction().unwrap();
        tx.execute_batch(migration.sql)
            .unwrap_or_else(|e| panic!("{}: {e}", migration.script));
        tx.commit().unwrap();
    } else {
        db.execute_batch(migration.sql)
            .unwrap_or_else(|e| panic!("{}: {e}", migration.script));
    }
    insert(db, row);
}

/// A history row; `installed_by` is empty, as Flyway writes it on SQLite (`flyway-table.json`).
pub(crate) fn insert(db: &Connection, row: &HistoryRow) {
    db.execute(
        "INSERT INTO flyway_schema_history(installed_rank, version, description, type, script, checksum, installed_by, execution_time, success)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, '', 0, ?7)",
        params![row.installed_rank, row.version, row.description, row.kind, row.script, row.checksum, row.success],
    )
    .unwrap();
}
