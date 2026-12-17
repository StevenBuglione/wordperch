//! Snapshots of a database migrated the way Flyway does it: what `backup create-with-originals` and a backup job
//! write, checked as `backup verify` checks them, and the manifest bytes Kotlin writes.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_store::Store;
use wordperch_store::snapshot::{self, Manifest, Original, SnapshotError};

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// A migrated database whose editions name `originals`, kept under `assets/originals`, and one more original
/// evicted under the owner's cap, which a snapshot leaves out.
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
    // Nothing is left beside it but the snapshot.
    let names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(snapshot::STAGING_PREFIX))
        .collect();
    assert!(names.is_empty(), "{names:?}");
    // A second snapshot can't take the same folder.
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

/// The manifests Kotlin writes for these values (`BackupRecoveryTest.theBackupManifestVectorsAreWhatThisServerWrites`).
#[test]
fn manifests_are_written_as_kotlin_writes_them() {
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
