//! A database's schema and history as `FlywayHistoryFixtureTest` records them in `tests/fixtures/store`, for the
//! migration tests (`migrate.rs`, `continuity.rs`), which include it with `#[path]`.

use std::path::Path;

use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub(crate) fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/store")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `sqlite_master` without SQLite's own entries, by type and name.
pub(crate) fn schema(db: &Connection) -> Vec<Value> {
    let mut statement = db
        .prepare(
            r"SELECT type, name, tbl_name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite\_%' ESCAPE '\'
              ORDER BY type, name",
        )
        .unwrap();
    let rows = statement.query_map([], |r| {
        Ok(json!({
            "type": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
            "tbl_name": r.get::<_, String>(2)?, "sql": r.get::<_, Option<String>>(3)?,
        }))
    });
    rows.unwrap().map(Result::unwrap).collect()
}

/// The fixture's digest of a schema: each entry's type, name, table and SQL, each followed by NUL, and a newline
/// after each entry.
pub(crate) fn digest(schema: &[Value]) -> String {
    let mut sha = Sha256::new();
    for entry in schema {
        for key in ["type", "name", "tbl_name", "sql"] {
            sha.update(entry[key].as_str().unwrap_or_default().as_bytes());
            sha.update([0]);
        }
        sha.update(b"\n");
    }
    sha.finalize().iter().fold(String::new(), |mut hex, b| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// Every column of every history row, as `flyway-table.json` records it: what changes with every run is given as
/// its SQLite type and shape (each digit written `9`).
pub(crate) fn history(db: &Connection) -> Vec<Value> {
    let mut statement = db
        .prepare(
            "SELECT installed_rank, version, description, type, script, checksum, installed_by, typeof(installed_by),
                    installed_on, typeof(installed_on), typeof(execution_time), CAST(success AS TEXT), typeof(success)
             FROM flyway_schema_history ORDER BY installed_rank",
        )
        .unwrap();
    let rows = statement.query_map([], |r| {
        let shape: String = r
            .get::<_, String>(8)?
            .chars()
            .map(|c| if c.is_ascii_digit() { '9' } else { c })
            .collect();
        Ok(json!({
            "installed_rank": r.get::<_, i64>(0)?, "version": r.get::<_, Option<String>>(1)?,
            "description": r.get::<_, String>(2)?, "type": r.get::<_, String>(3)?, "script": r.get::<_, String>(4)?,
            "checksum": r.get::<_, Option<i32>>(5)?, "installed_by": r.get::<_, String>(6)?,
            "installed_by_type": r.get::<_, String>(7)?, "installed_on_shape": shape,
            "installed_on_type": r.get::<_, String>(9)?, "execution_time_type": r.get::<_, String>(10)?,
            "success": r.get::<_, String>(11)?, "success_type": r.get::<_, String>(12)?,
        }))
    });
    rows.unwrap().map(Result::unwrap).collect()
}
