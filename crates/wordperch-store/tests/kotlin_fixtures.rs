//! The crate against what the Kotlin store really does, as `FlywayHistoryFixtureTest` records it in
//! `tests/fixtures/store`: Flyway's history rows and table, the schema it migrates to, and the settings of a Kotlin
//! connection.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

mod common;

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use wordperch_store::{Connection, Store, StoreError, migrations};

#[test]
fn every_embedded_migration_has_flyways_version_description_and_checksum() {
    let rows = common::history();
    let embedded = migrations();
    assert_eq!(rows.len(), embedded.len(), "one history row per migration");
    for (row, migration) in rows.iter().zip(embedded) {
        assert_eq!(row.script, migration.script);
        assert_eq!(
            row.version.as_deref(),
            Some(migration.version.as_str()),
            "{}",
            row.script
        );
        assert_eq!(row.description, migration.description, "{}", row.script);
        assert_eq!(row.kind, "SQL", "{}", row.script);
        assert_eq!(row.checksum, Some(migration.checksum), "{}", row.script);
        assert!(row.success, "{}", row.script);
    }
}

#[derive(Deserialize)]
struct Pragmas {
    pragmas: BTreeMap<String, String>,
}

fn pragmas(db: &Connection, names: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    names
        .keys()
        .map(|name| {
            let value = db
                .query_row(&format!("PRAGMA {name}"), [], |row| {
                    row.get::<_, rusqlite::types::Value>(0)
                })
                .unwrap();
            let text = match value {
                rusqlite::types::Value::Integer(n) => n.to_string(),
                rusqlite::types::Value::Text(t) => t,
                other => format!("{other:?}"),
            };
            (name.clone(), text)
        })
        .collect()
}

#[test]
fn connections_have_the_kotlin_stores_settings() {
    let text = std::fs::read_to_string(common::fixtures().join("connection-pragmas.json")).unwrap();
    let kotlin = serde_json::from_str::<Pragmas>(&text).unwrap().pragmas;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(common::migrated(dir.path(), usize::MAX)).unwrap();

    let writer = store.write(|tx| Ok::<_, StoreError>(pragmas(tx, &kotlin))).unwrap();
    assert_eq!(writer, kotlin, "the writer connection");

    let reader = store.read(|db| Ok::<_, StoreError>(pragmas(db, &kotlin))).unwrap();
    let mut expected = kotlin.clone();
    expected.insert("query_only".into(), "1".into());
    assert_eq!(reader, expected, "a read connection, which is also query_only");
}

fn fixture(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(common::fixtures().join(name)).unwrap()).unwrap()
}

/// `sqlite_master` without SQLite's own entries, by type and name, as `FlywayHistoryFixtureTest` reads it.
fn schema(db: &Connection, filter: &str) -> Vec<Value> {
    let sql = format!(
        r"SELECT type, name, tbl_name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite\_%' ESCAPE '\' AND {filter}
          ORDER BY type, name"
    );
    let mut statement = db.prepare(&sql).unwrap();
    let rows = statement.query_map([], |r| {
        Ok(serde_json::json!({
            "type": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
            "tbl_name": r.get::<_, String>(2)?, "sql": r.get::<_, Option<String>>(3)?,
        }))
    });
    rows.unwrap().map(Result::unwrap).collect()
}

/// The fixture's digest: each entry's type, name, table and SQL, each followed by NUL, and a newline after each.
fn digest(schema: &[Value]) -> String {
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

#[test]
fn the_history_table_and_rows_are_flyways() {
    let table = fixture("flyway-table.json");
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(common::migrated(dir.path(), usize::MAX)).unwrap();
    assert_eq!(
        Value::Array(schema(&db, "tbl_name = 'flyway_schema_history'")),
        table["schema"],
        "the tests' history table is Flyway's"
    );
    for row in table["rows"].as_array().unwrap() {
        // What a Rust runner must write: Flyway leaves `installed_by` empty on SQLite, and `success` is an integer.
        assert_eq!(row["installed_by"], "", "{row}");
        assert_eq!(row["success"], "1", "{row}");
        assert_eq!(row["installed_on_shape"], "9999-99-99 99:99:99.999", "{row}");
    }
}

#[test]
fn the_embedded_migrations_make_flyways_schema_at_every_step() {
    let expected = fixture("schema.json");
    let steps = expected["steps"].as_array().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open(common::migrated(dir.path(), 0)).unwrap();
    // As Flyway's connections (`enforceForeignKeys`): a table rename then rewrites the references to it.
    db.pragma_update(None, "foreign_keys", true).unwrap();
    let rows = common::history();
    assert_eq!(steps.len(), migrations().len(), "one digest per migration");
    for ((migration, row), step) in migrations().iter().zip(&rows).zip(steps) {
        common::apply(&mut db, migration, row);
        assert_eq!(step["version"], migration.version.as_str());
        assert_eq!(
            step["sha256"].as_str(),
            Some(digest(&schema(&db, "1")).as_str()),
            "the schema after {}",
            migration.script
        );
    }
    assert_eq!(Value::Array(schema(&db, "1")), expected["schema"]);
    for (name, value) in expected["database"].as_object().unwrap() {
        let actual: rusqlite::types::Value = db.query_row(&format!("PRAGMA {name}"), [], |r| r.get(0)).unwrap();
        let actual = match actual {
            rusqlite::types::Value::Integer(n) => n.to_string(),
            rusqlite::types::Value::Text(t) => t,
            other => format!("{other:?}"),
        };
        assert_eq!(Some(actual.as_str()), value.as_str(), "PRAGMA {name}");
    }
}
