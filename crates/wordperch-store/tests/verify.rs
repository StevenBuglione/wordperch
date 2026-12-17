//! `Store::verify` on databases migrated the way Flyway does it, from the embedded files and the Kotlin fixture.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

mod common;

use rusqlite::Connection;
use wordperch_store::{SchemaError, Store, StoreError, migrations};

fn schema_error(result: Result<wordperch_store::SchemaReport, StoreError>) -> SchemaError {
    match result {
        Err(StoreError::Schema(error)) => error,
        other => panic!("expected a schema error, got {other:?}"),
    }
}

#[test]
fn a_fully_migrated_database_passes() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(common::migrated(dir.path(), usize::MAX)).unwrap();
    let report = store.verify().unwrap();
    let newest = &migrations().last().unwrap().version;
    assert_eq!(report.version.as_ref(), Some(newest));
    assert_eq!(report.applied, migrations().len());
    assert!(report.is_current());
}

#[test]
fn healthy_needs_the_installation_row_the_kotlin_store_inserts() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    let store = Store::open(&path).unwrap();
    assert!(!store.healthy().unwrap());
    Connection::open(&path)
        .unwrap()
        .execute("INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test')", [])
        .unwrap();
    assert!(store.healthy().unwrap());
}

#[test]
fn an_older_database_reports_the_migrations_kotlin_will_apply() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(common::migrated(dir.path(), 40)).unwrap();
    let report = store.verify().unwrap();
    assert_eq!(report.version.as_ref(), Some(&migrations()[39].version));
    assert_eq!(report.pending.len(), migrations().len() - 40);
    assert_eq!(report.pending[0].script, migrations()[40].script);
    assert!(!report.is_current());
}

#[test]
fn a_database_flyway_never_migrated_has_every_migration_pending() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.sqlite3");
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE t(v)")
        .unwrap();
    let report = Store::open(&path).unwrap().verify().unwrap();
    assert_eq!(report.version, None);
    assert_eq!(report.pending.len(), migrations().len());
}

#[test]
fn a_database_from_a_newer_build_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    let mut newer = common::history().pop().unwrap();
    newer.installed_rank += 1;
    newer.version = Some("999".into());
    newer.description = "from the future".into();
    newer.script = "V999__from_the_future.sql".into();
    common::insert(&Connection::open(&path).unwrap(), &newer);
    let error = schema_error(Store::open(&path).unwrap().verify());
    let newest = migrations().last().unwrap().version.to_string();
    assert!(
        matches!(&error, SchemaError::Newer { found, .. } if found.as_str() == "999"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "This database is at schema 999, made by a newer WordPerch. This build reads schema {newest} at most. \
             Nothing was changed. Start the newer build, or restore a backup from before that upgrade together \
             with the build that made it."
        )
    );
}

#[test]
fn a_changed_migration_is_reported_by_its_checksum() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE flyway_schema_history SET checksum = checksum + 1 WHERE version = '33'",
            [],
        )
        .unwrap();
    let error = schema_error(Store::open(&path).unwrap().verify());
    let SchemaError::Checksum {
        version,
        script,
        recorded,
        embedded,
    } = &error
    else {
        panic!("{error:?}");
    };
    assert_eq!(version.as_str(), "33");
    assert_eq!(*script, "V33__catalog.sql");
    assert_eq!(*recorded, Some(embedded.wrapping_add(1)));
}

#[test]
fn a_renamed_migration_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE flyway_schema_history SET description = 'other' WHERE version = '2'",
            [],
        )
        .unwrap();
    let error = schema_error(Store::open(&path).unwrap().verify());
    assert!(
        matches!(&error, SchemaError::Description { recorded, .. } if recorded == "other"),
        "{error:?}"
    );
}

#[test]
fn a_failed_migration_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE flyway_schema_history SET success = 0 WHERE version = '55'", [])
        .unwrap();
    let error = schema_error(Store::open(&path).unwrap().verify());
    assert!(
        matches!(&error, SchemaError::Failed { version, .. } if version.as_str() == "55"),
        "{error:?}"
    );
}

#[test]
fn a_skipped_migration_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    Connection::open(&path)
        .unwrap()
        .execute("DELETE FROM flyway_schema_history WHERE version = '20'", [])
        .unwrap();
    let error = schema_error(Store::open(&path).unwrap().verify());
    assert!(
        matches!(&error, SchemaError::Skipped { version, .. } if version.as_str() == "20"),
        "{error:?}"
    );
}

#[test]
fn an_applied_migration_this_build_lacks_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), usize::MAX);
    let mut gap = common::history().pop().unwrap();
    gap.installed_rank += 1;
    // V18 is a gap in the files: no build carries it.
    gap.version = Some("18".into());
    gap.description = "removed".into();
    gap.script = "V18__removed.sql".into();
    common::insert(&Connection::open(&path).unwrap(), &gap);
    let error = schema_error(Store::open(&path).unwrap().verify());
    assert!(
        matches!(&error, SchemaError::Missing { version, .. } if version.as_str() == "18"),
        "{error:?}"
    );
}

#[test]
fn verify_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = common::migrated(dir.path(), 10);
    let changes = || -> i64 {
        Connection::open(&path)
            .unwrap()
            .query_row("SELECT count(*) FROM flyway_schema_history", [], |row| row.get(0))
            .unwrap()
    };
    let before = changes();
    Store::open(&path).unwrap().verify().unwrap();
    assert_eq!(changes(), before);
}
