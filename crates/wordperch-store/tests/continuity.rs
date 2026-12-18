//! #8, the port of the Kotlin server's `UpgradeContinuityTest`: a synthetic household library is written the way
//! readers would have built it up, each piece on the first schema that could hold it, then carried through every
//! later migration one at a time by `migrate`. After each step, everything a reader made must read back the same,
//! and the schema must be the one Flyway made at that step (`tests/fixtures/store/schema.json`).
//!
//! Restoring a snapshot at the newest schema keeps it all too, less what a restore drops (M10 slice S2a, with
//! `backup restore`); an older build refusing a newer snapshot is in `tests/snapshot.rs`.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

#[path = "common/readers.rs"]
mod readers;
#[path = "common/schema.rs"]
mod schema;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rusqlite::Connection;
use serde_json::Value;
use wordperch_store::snapshot;
use wordperch_store::{DATABASE_FILE, Migrator, Store, migrate, migrations};

use readers::Rows;

struct Walk {
    _dir: tempfile::TempDir,
    state: PathBuf,
    assets: PathBuf,
    newest: u64,
    facts: BTreeMap<&'static str, Rows>,
}

fn number(version: &wordperch_store::SchemaVersion) -> u64 {
    version.as_str().parse().unwrap()
}

/// Start at V1 and take each migration on its own, writing the reader's history as the schema allows it.
fn walk() -> Walk {
    let dir = tempfile::tempdir().unwrap();
    let (state, assets) = (dir.path().join("state"), dir.path().join("assets"));
    let steps = schema::fixture("schema.json")["steps"].clone();
    assert_eq!(number(&migrations()[0].version), 1);
    let versions: BTreeSet<u64> = migrations().iter().map(|m| number(&m.version)).collect();
    assert!(
        readers::HISTORY.iter().all(|(at, _)| versions.contains(at)),
        "every seeded schema exists"
    );
    let mut expected = BTreeMap::new();
    for (migration, step) in migrations().iter().zip(steps.as_array().unwrap()) {
        let version = number(&migration.version);
        Migrator::new(&state, &assets).target(&migration.version).run().unwrap();
        let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        assert_eq!(step["version"], migration.version.as_str());
        assert_eq!(
            step["sha256"].as_str(),
            Some(schema::digest(&schema::schema(&db)).as_str()),
            "the schema after {}",
            migration.script
        );
        let now = readers::read(&db, version);
        for (name, rows) in &expected {
            assert_eq!(Some(rows), now.get(name), "V{version} changed the reader's {name}");
        }
        readers::write(&db, version);
        expected = readers::read(&db, version);
    }
    for (name, rows) in &expected {
        assert!(!rows.is_empty(), "the walk wrote {name}");
    }
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    assert_eq!(readers::rows(&db, "PRAGMA integrity_check"), [[Some("ok".to_owned())]]);
    assert_eq!(readers::rows(&db, "PRAGMA foreign_key_check"), Rows::new());
    assert_eq!(
        Value::Array(schema::schema(&db)),
        schema::fixture("schema.json")["schema"]
    );
    assert_eq!(
        Value::Array(schema::history(&db)),
        schema::fixture("flyway-table.json")["rows"],
        "one migration at a time writes Flyway's rows too"
    );
    Walk {
        _dir: dir,
        state,
        assets,
        newest: versions.last().copied().unwrap(),
        facts: expected,
    }
}

/// #182: a new table either joins the walk or says why it holds nothing a reader or the owner keeps.
#[test]
fn every_table_is_checked_or_says_why_not() {
    let dir = tempfile::tempdir().unwrap();
    migrate(&dir.path().join("state"), &dir.path().join("assets")).unwrap();
    let db = Connection::open(dir.path().join("state").join(DATABASE_FILE)).unwrap();
    let tables: BTreeSet<String> = readers::rows(
        &db,
        "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'",
    )
    .into_iter()
    .map(|row| row[0].clone().unwrap())
    .collect();
    let checked = readers::checked();
    let unchecked: BTreeSet<String> = readers::NOT_READER_DATA
        .iter()
        .flat_map(|(_, tables)| tables.iter().map(|t| (*t).to_owned()))
        .collect();
    let missing: BTreeSet<_> = tables
        .difference(&checked)
        .filter(|t| !unchecked.contains(*t))
        .collect();
    assert!(
        missing.is_empty(),
        "Seed each new table in readers::HISTORY and add a fact, or give the reason in readers::NOT_READER_DATA: {missing:?}"
    );
    assert_eq!(
        unchecked.difference(&tables).count(),
        0,
        "NOT_READER_DATA names tables that no longer exist"
    );
    assert_eq!(unchecked.intersection(&checked).count(), 0);
    assert_eq!(checked.difference(&tables).count(), 0);
}

#[test]
fn every_migration_keeps_what_readers_made() {
    let walk = walk();
    let some = |values: &[&str]| vec![values.iter().map(|v| Some((*v).to_owned())).collect::<Vec<_>>()];
    // The finish recorded by V43 came from Bob's earlier mark, and the flashcard got its review from V50's trigger.
    assert_eq!(
        walk.facts["finished books"],
        some(&["bob", "harbor", "1700000401", "mark"])
    );
    assert_eq!(
        walk.facts["card reviews"],
        some(&["alice", "card-1", "1", "2", "2", "1700086400"])
    );
    // The server opens the walked database without further changes: nothing to apply, the installation row kept.
    let migrated = migrate(&walk.state, &walk.assets).unwrap();
    assert_eq!(migrated.applied, 0);
    let db = Connection::open(walk.state.join(DATABASE_FILE)).unwrap();
    assert_eq!(readers::read(&db, walk.newest), walk.facts);
}

#[test]
fn an_older_build_refuses_a_newer_database_and_changes_nothing() {
    let walk = walk();
    migrate(&walk.state, &walk.assets).unwrap();
    let database = walk.state.join(DATABASE_FILE);
    let before = std::fs::read(&database).unwrap();
    let previous = migrations().len() - 1;
    let refusal = Migrator::new(&walk.state, &walk.assets)
        .migrations(&migrations()[..previous])
        .run()
        .unwrap_err();
    assert_eq!(
        refusal.to_string(),
        format!(
            "This database is at schema {}, made by a newer WordPerch. This build reads schema {} at most. Nothing \
             was changed. Start the newer build, or restore a backup from before that upgrade together with the \
             build that made it.",
            walk.newest,
            migrations()[previous - 1].version
        )
    );
    assert_eq!(
        std::fs::read(&database).unwrap(),
        before,
        "the refusal changed the database"
    );
    migrate(&walk.state, &walk.assets).unwrap();
    let db = Connection::open(&database).unwrap();
    assert_eq!(readers::read(&db, walk.newest), walk.facts);
}

#[test]
fn restore_at_the_newest_schema_keeps_what_readers_made() {
    let walk = walk();
    migrate(&walk.state, &walk.assets).unwrap();
    let store = Store::open(walk.state.join(DATABASE_FILE)).unwrap();
    let root = walk.state.parent().unwrap().to_owned();
    let snap = root.join("snapshot");
    let manifest = snapshot::write(&store, &snap, None, &mut |_, _| true, &|| {
        "2026-12-18T00:00:00Z".to_owned()
    })
    .unwrap();
    assert_eq!(u64::try_from(manifest.schema).unwrap(), walk.newest);
    assert_eq!(snapshot::verify(&snap).unwrap(), manifest);
    let restored = root.join("restored");
    snapshot::restore(&snap, &restored, migrations()).unwrap();
    migrate(&restored, &root.join("restored-assets")).unwrap();
    let db = Connection::open(restored.join(DATABASE_FILE)).unwrap();
    assert_eq!(readers::read(&db, walk.newest), walk.facts);
    // What restore deliberately drops: sign-ins, queued grades, and the review rows' IDs.
    assert_eq!(
        readers::rows(
            &db,
            "SELECT (SELECT count(*) FROM reader_session), (SELECT count(*) FROM ai_card_action)"
        ),
        [[Some("0".to_owned()), Some("0".to_owned())]]
    );
    let live = Connection::open(walk.state.join(DATABASE_FILE)).unwrap();
    assert_eq!(
        readers::rows(&live, "SELECT count(*) FROM reader_session"),
        [[Some("1".to_owned())]]
    );
    let ids = "SELECT id FROM ai_card_review ORDER BY note_id";
    assert_ne!(readers::rows(&live, ids), readers::rows(&db, ids));
}
