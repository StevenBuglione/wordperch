//! The crate against what the Kotlin store really does, as `FlywayHistoryFixtureTest` records it in
//! `tests/fixtures/store`: Flyway's history rows and the settings of a Kotlin connection.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

mod common;

use std::collections::BTreeMap;

use serde::Deserialize;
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
