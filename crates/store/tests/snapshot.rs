#![cfg(test)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_store::snapshot::{self, Manifest, Original, SnapshotError};
use wordperch_store::{SchemaError, Store, StoreError};

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn install(dir: &Path, originals: &[&[u8]]) -> (Store, Vec<String>) {
    let path = common::migrated(dir, usize::MAX);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
         INSERT INTO library_connection(id, generation, base_url) VALUES('synthetic',1,'https://fixture.example');
         INSERT INTO library_series(id) VALUES('series');",
    )
    .unwrap();
    let folder = dir.join("assets/originals");
    fs::create_dir_all(&folder).unwrap();
    let mut digests = Vec::new();
    for (index, bytes) in originals.iter().enumerate() {
        let digest = sha(bytes);
        fs::write(folder.join(format!("{digest}.epub")), bytes).unwrap();
        db.execute(
            "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES(?,'series',?,'wp-epub-text-1')",
            (format!("edition-{index}"), &digest),
        )
        .unwrap();
        digests.push(digest);
    }
    let evicted = sha(b"evicted");
    db.execute(
        "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('evicted','series',?,'wp-epub-text-1')",
        [&evicted],
    )
    .unwrap();
    db.execute(
        "INSERT INTO offline_original(sha256, bytes, last_read_at, evicted_at) VALUES(?, 7, 1, 2)",
        [&evicted],
    )
    .unwrap();
    digests.sort();
    (Store::open(&path).unwrap(), digests)
}

fn captured() -> String {
    "2026-12-17T20:15:03.123456Z".to_owned()
}

#[test]
fn a_snapshot_with_originals_verifies_and_counts_each_step() {
    let dir = tempfile::tempdir().unwrap();
    let (store, digests) = install(dir.path(), &[b"Synthetic original one", b"Synthetic original two"]);
    let target = dir.path().join("snapshot");
    let mut steps = Vec::new();
    let manifest = snapshot::write(
        &store,
        &target,
        Some(&dir.path().join("assets")),
        &mut |done, total| {
            steps.push((done, total));
            true
        },
        &captured,
    )
    .unwrap();
    assert_eq!(steps, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(manifest.format, 2);
    assert_eq!(
        manifest.originals.iter().map(|o| o.sha256.clone()).collect::<Vec<_>>(),
        digests
    );
    assert_eq!(snapshot::verify(&target).unwrap(), manifest);
    assert_eq!(
        fs::read_to_string(target.join("manifest.json")).unwrap(),
        manifest.to_text()
    );
    assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(
        fs::metadata(target.join("wordperch.sqlite3"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(snapshot::STAGING_PREFIX))
        .collect();
    assert!(names.is_empty(), "{names:?}");
    let again = snapshot::write(&store, &target, None, &mut |_, _| true, &captured);
    assert!(matches!(again, Err(SnapshotError::Check(_))));
}

#[test]
fn a_changed_or_missing_original_is_refused_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (store, digests) = install(dir.path(), &[b"Synthetic original one"]);
    let assets = dir.path().join("assets");
    let target = dir.path().join("snapshot");
    snapshot::write(&store, &target, Some(&assets), &mut |_, _| true, &captured).unwrap();
    fs::write(target.join(format!("originals/{}.epub", digests[0])), b"tampered").unwrap();
    assert!(matches!(snapshot::verify(&target), Err(SnapshotError::Check(_))));

    fs::remove_file(assets.join(format!("originals/{}.epub", digests[0]))).unwrap();
    let missing = dir.path().join("missing");
    let result = snapshot::write(&store, &missing, Some(&assets), &mut |_, _| true, &captured);
    assert!(matches!(result, Err(SnapshotError::Check(_))), "{result:?}");
    assert!(!missing.exists());
}

#[test]
fn a_stopped_snapshot_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[b"Synthetic original one"]);
    let target = dir.path().join("snapshot");
    let result = snapshot::write(
        &store,
        &target,
        Some(&dir.path().join("assets")),
        &mut |done, _| done < 2,
        &captured,
    );
    assert!(matches!(result, Err(SnapshotError::Stopped)));
    assert!(!target.exists());
    let left = fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(snapshot::STAGING_PREFIX)
        })
        .count();
    assert_eq!(left, 0);
}

#[test]
fn a_damaged_database_copy_fails_its_checksum() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[]);
    let target = dir.path().join("snapshot");
    let manifest = snapshot::write(&store, &target, None, &mut |_, _| true, &captured).unwrap();
    assert_eq!((manifest.format, manifest.originals.len()), (1, 0));
    assert!(!manifest.to_text().contains("originals"));
    let mut bytes = fs::read(target.join("wordperch.sqlite3")).unwrap();
    bytes.push(1);
    fs::write(target.join("wordperch.sqlite3"), bytes).unwrap();
    assert!(matches!(snapshot::verify(&target), Err(SnapshotError::Check(_))));
}

#[test]
fn manifests_are_written_byte_for_byte() {
    for name in [
        "backup-manifest-1.json",
        "backup-manifest-2.json",
        "backup-manifest-2-none.json",
    ] {
        let text = fs::read_to_string(common::fixtures().join(name)).unwrap();
        let manifest = Manifest::parse(&text).unwrap();
        assert_eq!(manifest.to_text(), text, "{name}");
    }
    let two = Manifest::parse(&fs::read_to_string(common::fixtures().join("backup-manifest-2.json")).unwrap()).unwrap();
    assert_eq!(
        two.originals[1],
        Original {
            sha256: "403a3ed256e99e9fa0a375514ba2f2e30200b7fe57e6e556ae93aa439f96a0a1".into(),
            bytes: snapshot::MAX_ORIGINAL_BYTES,
        }
    );
    assert!(Manifest::parse(r#"{"format":1,"schema":1,"sha256":"a","bytes":1,"capturedAt":"x","extra":1}"#).is_err());
}

#[test]
fn the_commands_print_the_manifest_on_one_line() {
    let two = Manifest::parse(&fs::read_to_string(common::fixtures().join("backup-manifest-2.json")).unwrap()).unwrap();
    let line = two.to_line();
    assert!(line.starts_with(r#"{"format":2,"schema":"#), "{line}");
    assert!(line.contains(r#","originals":[{"sha256":""#), "{line}");
    assert_eq!(Manifest::parse(&line).unwrap(), two);
    let one = Manifest::parse(&fs::read_to_string(common::fixtures().join("backup-manifest-1.json")).unwrap()).unwrap();
    assert_eq!(
        one.to_line(),
        format!(
            r#"{{"format":1,"schema":{},"sha256":"{}","bytes":{},"capturedAt":"{}"}}"#,
            one.schema, one.sha256, one.bytes, one.captured_at
        )
    );
}

#[test]
fn a_restore_is_a_new_state_without_the_old_servers_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let (store, digests) = install(dir.path(), &[b"Synthetic original one"]);
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT OR IGNORE INTO installation(singleton, id) VALUES(1, 'installation');
                 INSERT INTO admin_session VALUES(X'01', 4102444800);
                 INSERT INTO bootstrap_challenge VALUES(1, X'02', 4102444800, 0, 1);
                 INSERT INTO installation_audit(action, occurred_at) VALUES('fixture-pre-backup', 1);
                 INSERT INTO server_job(id, kind, subject, title, state, position, created_at)
                     VALUES('job', 'backup', 'server', 'Back up the server', 'queued', 1, 1);",
            )
            .map_err(StoreError::from)
        })
        .unwrap();
    let snap = dir.path().join("snapshot");
    let manifest = snapshot::write(
        &store,
        &snap,
        Some(&dir.path().join("assets")),
        &mut |_, _| true,
        &captured,
    )
    .unwrap();
    let target = dir.path().join("restored");
    assert_eq!(
        snapshot::restore(&snap, &target, wordperch_store::migrations()).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read(target.join(format!("originals/{}.epub", digests[0]))).unwrap(),
        b"Synthetic original one"
    );
    assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(!target.join("wordperch.sqlite3-wal").exists());
    let db = Connection::open(target.join("wordperch.sqlite3")).unwrap();
    let count = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM admin_session"), 0);
    assert_eq!(count("SELECT count(*) FROM bootstrap_challenge"), 0);
    assert_eq!(count("SELECT count(*) FROM server_job"), 0);
    assert_eq!(
        count("SELECT count(*) FROM installation_audit WHERE action='fixture-pre-backup'"),
        1
    );
    let mode: String = db.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    assert_eq!(mode, "delete");
    drop(db);
    assert_eq!(
        store
            .read(|db| {
                db.query_row("SELECT count(*) FROM admin_session", [], |r| r.get::<_, i64>(0))
                    .map_err(StoreError::from)
            })
            .unwrap(),
        1
    );

    let again = snapshot::restore(&snap, &target, wordperch_store::migrations()).unwrap_err();
    assert_eq!(again.to_string(), "Choose a new destination directory.");
    let mut bytes = fs::read(snap.join("wordperch.sqlite3")).unwrap();
    bytes.push(1);
    fs::write(snap.join("wordperch.sqlite3"), bytes).unwrap();
    let damaged = dir.path().join("damaged");
    let refused = snapshot::restore(&snap, &damaged, wordperch_store::migrations()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "The database snapshot does not match its checksum manifest."
    );
    assert!(!damaged.exists());
}

#[test]
fn an_older_build_refuses_a_newer_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[]);
    let snap = dir.path().join("snapshot");
    let manifest = snapshot::write(&store, &snap, None, &mut |_, _| true, &captured).unwrap();
    let all = wordperch_store::migrations();
    let older = &all[..all.len() - 1];
    let target = dir.path().join("restored-by-older");
    let refused = snapshot::restore(&snap, &target, older).unwrap_err();
    assert!(matches!(refused, SnapshotError::Schema(_)), "{refused:?}");
    assert_eq!(
        refused.to_string(),
        format!(
            "This database is at schema {}, made by a newer WordPerch. This build reads schema {} at most. Nothing \
             was changed. Start the newer build, or restore a backup from before that upgrade together with the \
             build that made it.",
            manifest.schema,
            older.last().unwrap().version
        )
    );
    assert!(!target.exists());
    let left = fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(snapshot::STAGING_PREFIX)
        })
        .count();
    assert_eq!(left, 0);
    let restored = snapshot::restore(&snap, &dir.path().join("restored"), all).unwrap();
    assert_eq!(restored.schema, manifest.schema);
}

#[test]
fn a_snapshot_that_went_past_a_migration_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[]);
    store
        .write(|db| Ok::<_, StoreError>(db.execute("DELETE FROM flyway_schema_history WHERE version='104'", [])?))
        .unwrap();
    let snap = dir.path().join("snapshot");
    snapshot::write(&store, &snap, None, &mut |_, _| true, &captured).unwrap();
    let target = dir.path().join("restored");
    let refused = snapshot::restore(&snap, &target, wordperch_store::migrations()).unwrap_err();
    assert!(
        matches!(&refused, SnapshotError::Schema(SchemaError::Skipped { version, .. }) if version.as_str() == "104"),
        "{refused:?}"
    );
    assert!(!target.exists());
}

#[test]
fn a_restore_drops_local_model_grants_from_an_old_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let v48 = wordperch_store::migrations()
        .iter()
        .find(|m| m.version.as_str() == "48")
        .unwrap();
    wordperch_store::Migrator::new(&old, &dir.path().join("assets"))
        .target(&v48.version)
        .run()
        .unwrap();
    let db = Connection::open(old.join("wordperch.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://127.0.0.1:1234');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES
             ('reader1','c1',1,'Reader',x'01',1), ('reader2','c1',2,'Reader',x'01',1), ('reader3','c1',3,'Reader',x'01',1);
         INSERT INTO local_provider_grant VALUES('reader1','fixture',1,0),('reader2','fixture',1,1);",
    )
    .unwrap();
    drop(db);
    let snap = dir.path().join("snapshot");
    fs::create_dir(&snap).unwrap();
    let file = snap.join("wordperch.sqlite3");
    fs::copy(old.join("wordperch.sqlite3"), &file).unwrap();
    let bytes = fs::read(&file).unwrap();
    fs::write(
        snap.join("manifest.json"),
        format!(
            r#"{{"format":1,"schema":48,"sha256":"{}","bytes":{},"capturedAt":"2026-12-18T00:00:00.123456Z"}}"#,
            sha(&bytes),
            bytes.len()
        ),
    )
    .unwrap();
    let restored = dir.path().join("restored");
    let manifest = snapshot::restore(&snap, &restored, wordperch_store::migrations()).unwrap();
    assert_eq!(manifest.schema, 48);
    let grants = |state: &Path| {
        Connection::open(state.join("wordperch.sqlite3"))
            .unwrap()
            .query_row("SELECT count(*) FROM local_provider_grant", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(grants(&restored), 0);
    assert_eq!(grants(&old), 2);
    let migrated = wordperch_store::migrate(&restored, &dir.path().join("assets-restore")).unwrap();
    assert_eq!(
        migrated.version.as_ref(),
        wordperch_store::migrations().last().map(|m| &m.version)
    );
}

#[test]
fn a_restore_ends_unfinished_model_runs_as_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[]);
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                     VALUES('one','synthetic','1','Reader',x'01',1);
                 INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
                     VALUES('one','run','series','ask','fixture','local','running',1);",
            )
            .map_err(StoreError::from)
        })
        .unwrap();
    let snap = dir.path().join("snapshot");
    snapshot::write(&store, &snap, None, &mut |_, _| true, &captured).unwrap();
    let restored = dir.path().join("restored");
    snapshot::restore(&snap, &restored, wordperch_store::migrations()).unwrap();
    let (state, finished): (String, Option<i64>) = Connection::open(restored.join("wordperch.sqlite3"))
        .unwrap()
        .query_row("SELECT state, finished_at FROM ai_operation", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(state, "unknown");
    assert!(finished.is_some_and(|at| at > 1_700_000_000));
    let live: String = store
        .read(|db| {
            db.query_row("SELECT state FROM ai_operation", [], |r| r.get(0))
                .map_err(StoreError::from)
        })
        .unwrap();
    assert_eq!(live, "running");
}

#[test]
fn a_later_snapshot_links_the_originals_an_earlier_one_holds() {
    use std::os::unix::fs::MetadataExt as _;

    let dir = tempfile::tempdir().unwrap();
    let (store, digests) = install(dir.path(), &[b"Synthetic original one", b"Synthetic original two"]);
    let assets = dir.path().join("assets");
    let (first, second) = (dir.path().join("first"), dir.path().join("second"));
    snapshot::write(&store, &first, Some(&assets), &mut |_, _| true, &captured).unwrap();
    let held = |folder: &Path, digest: &str| folder.join(format!("originals/{digest}.epub"));
    let damaged = held(&first, &digests[1]);
    fs::write(&damaged, b"Synthetic damage").unwrap();
    let sources = snapshot::Sources {
        assets: Some(&assets),
        earlier: Some(&first),
    };
    snapshot::write_from(&store, &second, sources, &mut |_, _| true, &captured).unwrap();
    snapshot::verify(&second).unwrap();
    let inode = |path: &Path| fs::metadata(path).unwrap().ino();
    assert_eq!(
        inode(&held(&first, &digests[0])),
        inode(&held(&second, &digests[0])),
        "an unchanged original takes no more space"
    );
    assert_ne!(
        inode(&damaged),
        inode(&held(&second, &digests[1])),
        "a damaged one is copied again"
    );
    fs::remove_dir_all(&first).unwrap();
    snapshot::verify(&second).unwrap();
}

#[test]
fn a_symlink_in_an_earlier_snapshot_is_never_followed() {
    let dir = tempfile::tempdir().unwrap();
    let (store, digests) = install(dir.path(), &[b"Synthetic original one"]);
    let assets = dir.path().join("assets");
    let earlier = dir.path().join("earlier");
    fs::create_dir_all(earlier.join("originals")).unwrap();
    let name = format!("originals/{}.epub", digests[0]);
    std::os::unix::fs::symlink(assets.join(&name), earlier.join(&name)).unwrap();
    let sources = snapshot::Sources {
        assets: Some(&assets),
        earlier: Some(&earlier),
    };
    let later = dir.path().join("later");
    snapshot::write_from(&store, &later, sources, &mut |_, _| true, &captured).unwrap();
    assert!(fs::symlink_metadata(later.join(&name)).unwrap().is_file());
}

#[test]
fn the_space_a_snapshot_needs_leaves_out_what_an_earlier_one_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[&[b'a'; 1_000], &[b'b'; 500]]);
    let assets = dir.path().join("assets");
    let earlier = dir.path().join("earlier");
    snapshot::write(&store, &earlier, Some(&assets), &mut |_, _| true, &captured).unwrap();
    let needed = |assets, earlier| snapshot::space_needed(&store, snapshot::Sources { assets, earlier }).unwrap();
    let database = needed(None, None);
    assert!(database > 0);
    assert_eq!(needed(Some(assets.as_path()), None), database + 1_500);
    assert_eq!(needed(Some(assets.as_path()), Some(earlier.as_path())), database);
    assert!(snapshot::free_space(dir.path()).unwrap() > 0);
}

#[test]
fn no_backup_holds_the_key_to_the_storage_it_is_copied_to() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = install(dir.path(), &[]);
    let secret = b"sealed-key-of-the-storage".repeat(400);
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO backup_storage(singleton,address,bucket,region,key_id,secret,set_id,set_key)
                 VALUES(1,'https://storage.example','bucket','region','key-id-of-the-storage',?,'set',?)",
                (&secret, &secret),
            )?;
            tx.execute("INSERT INTO backup_storage_former VALUES('older-set',?,1)", [&secret])?;
            Ok::<_, StoreError>(())
        })
        .unwrap();
    let target = dir.path().join("backup");
    snapshot::write(&store, &target, None, &mut |_, _| true, &captured).unwrap();
    snapshot::verify(&target).unwrap();
    let bytes = fs::read(target.join("wordperch.sqlite3")).unwrap();
    for hidden in ["sealed-key-of-the-storage", "key-id-of-the-storage", "older-set"] {
        assert!(
            !bytes.windows(hidden.len()).any(|part| part == hidden.as_bytes()),
            "{hidden}"
        );
    }
    let kept: i64 = store
        .read(|db| Ok::<_, StoreError>(db.query_row("SELECT count(*) FROM backup_storage", [], |row| row.get(0))?))
        .unwrap();
    assert_eq!(kept, 1);
}
