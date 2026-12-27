#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_library::offline;
use wordperch_reading::evidence;
use wordperch_reading::position::{self, Saved, TvSave};
use wordperch_store::Error;
use wordperch_store::{DATABASE_FILE, Store, migrations};

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
         INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_active_source VALUES(1, 'c1');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_series(id) VALUES('book');
         INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('ed', 'book', 'sha', 'wp-text-1');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('ed', 'one.xhtml', 'Call me Ishmael.', 'a');
         INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'aa', 'ann', 4000000000);",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

const NOW: i64 = 1_772_625_600;

fn request(offset: i32) -> CheckpointRequest {
    CheckpointRequest {
        href: "one.xhtml".into(),
        offset,
        device: Some(" Pixel 9 ".into()),
        reading: Reading::default(),
    }
}

#[test]
fn a_save_is_answered_again_for_its_operation_and_refused_for_another() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let Saved::Saved(first) = position::save(db, "ann", "ed", "operation-0000001", 0, &request(5))? else {
                panic!("a first save is written");
            };
            assert_eq!((first.revision, first.saved_by.as_deref()), (1, Some("Pixel 9")));
            let Saved::Saved(again) = position::save(db, "ann", "ed", "operation-0000001", 0, &request(5))? else {
                panic!("a replay is answered");
            };
            assert_eq!((again.revision, again.saved_by), (1, None));
            assert_eq!(
                position::save(db, "ann", "ed", "operation-0000001", 0, &request(6))?,
                Saved::Conflict
            );
            let Saved::Stale(Some(current)) = position::save(db, "ann", "ed", "operation-0000002", 0, &request(6))?
            else {
                panic!("another device moved on");
            };
            assert_eq!(current.revision, 1);
            assert!(current.saved_at.is_some(), "SQLite's clock stamps a save");
            assert!(matches!(
                position::save(db, "ann", "ed", "operation-0000003", 1, &request(99)),
                Err(Error::Failure("invalid_anchor"))
            ));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_tv_keeps_a_newer_place_and_clamps_its_own() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let (saved, place) = position::save_tv(
                db,
                "ann",
                "ed",
                TvSave {
                    href: "one.xhtml",
                    offset: 500,
                    expected_revision: None,
                    saved_by: Some("TV"),
                    reading: Reading::default(),
                },
            )?;
            assert!(saved);
            assert_eq!((place.offset, place.revision), (16, 1));
            let (saved, place) = position::save_tv(
                db,
                "ann",
                "ed",
                TvSave {
                    href: "one.xhtml",
                    offset: 3,
                    expected_revision: Some(7),
                    saved_by: Some("TV"),
                    reading: Reading::default(),
                },
            )?;
            assert!(!saved, "another device saved since");
            assert_eq!(place.offset, 16);
            assert!(matches!(
                position::save_tv(
                    db,
                    "ann",
                    "ed",
                    TvSave {
                        href: "two.xhtml",
                        offset: 3,
                        expected_revision: None,
                        saved_by: None,
                        reading: Reading::default(),
                    }
                ),
                Err(Error::Failure("book_not_found"))
            ));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_recovery_code_needs_a_place_and_replaces_the_last() {
    let (_dir, store) = store();
    store
        .write(|db| {
            assert!(matches!(
                position::export_recovery(db, "ann", "ed", "c".repeat(43).as_str(), "op-1", NOW),
                Err(Error::Failure("checkpoint_recovery_missing"))
            ));
            position::save(db, "ann", "ed", "operation-0000001", 0, &request(5))?;
            position::export_recovery(db, "ann", "ed", "a".repeat(43).as_str(), "op-1", NOW)?;
            let code = position::export_recovery(db, "ann", "ed", "b".repeat(43).as_str(), "op-2", NOW)?;
            assert_eq!(code.expires_at, NOW + position::RECOVERY_SECONDS);
            let left: i64 = db.query_row("SELECT count(*) FROM checkpoint_recovery", [], |r| r.get(0))?;
            assert_eq!(left, 1, "an unused code for the edition is replaced");
            assert!(matches!(
                position::preview_recovery(db, "ann", "ed", &code.code, NOW),
                Err(Error::Failure("checkpoint_recovery_invalid"))
            ));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_reader_who_moves_to_a_replaced_library_brings_a_place_along() {
    let (_dir, store) = store();
    let code = "a".repeat(43);
    store
        .write(|db| {
            db.execute_batch(
                "INSERT INTO library_copy VALUES('book','book','c1','1','1','origin',0,NULL);
                 INSERT INTO library_connection(id, generation, base_url) VALUES('c2', 2, 'http://kavita.test');
                 INSERT INTO library_series(id) VALUES('moved');
                 INSERT INTO library_copy VALUES('moved','moved','c2','1','1','origin',0,NULL);
                 INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('new', 'moved', 'sha', 'wp-text-1');
                 INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('new', 'one.xhtml', 'Call me Ishmael.', 'a');",
            )?;
            position::save(db, "ann", "ed", "operation-0000001", 0, &request(5))?;
            position::export_recovery(db, "ann", "ed", &code, "op-1", NOW)?;
            assert!(matches!(
                position::preview_recovery(db, "ann", "new", &code, NOW),
                Err(Error::Failure("checkpoint_recovery_invalid"))
            ));
            db.execute("UPDATE library_reader SET connection_id='c2' WHERE id='ann'", [])?;
            let preview = position::preview_recovery(db, "ann", "new", &code, NOW)?;
            assert_eq!((preview.source_generation, preview.offset), (1, 5));
            assert_eq!(position::restore_recovery(db, "ann", "new", &code, NOW)?.offset, 5);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn offline_access_lasts_thirty_days_from_the_last_confirmation() {
    let (_dir, store) = store();
    store
        .write(|db| {
            offline::confirm(db, "ann", "book", "Moby-Dick", NOW)?;
            offline::confirm(db, "ann", "book", "Moby Dick", NOW + 10)?;
            let late = NOW + 10 + offline::GRACE_SECONDS;
            assert_eq!(offline::title(db, "ann", "book", late)?.as_deref(), Some("Moby Dick"));
            assert_eq!(offline::title(db, "ann", "book", late + 1)?, None);
            offline::revoke(db, "ann", "book")?;
            assert_eq!(offline::title(db, "ann", "book", NOW)?, None);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_writer_lease_is_live_only_under_its_boot() {
    let (_dir, store) = store();
    let now_ms = NOW * 1000;
    store
        .write(|db| {
            db.execute(
                "INSERT OR REPLACE INTO reading_evidence_writer VALUES(?,?,?,?,?,?,?,?,0,?,NULL,?,?)",
                params![
                    "ann",
                    "ed",
                    "one.xhtml",
                    "7f6c1b2e-0000-4000-8000-000000000001",
                    "0123456789abcdef0123456789abcdef",
                    &[0xaa_u8][..],
                    0,
                    0,
                    0,
                    now_ms,
                    now_ms + 30_000
                ],
            )?;
            let boot = "0123456789abcdef0123456789abcdef";
            assert!(evidence::solo_writer_active(db, "ann", boot, now_ms)?);
            assert!(!evidence::solo_writer_active(
                db,
                "ann",
                "fedcba9876543210fedcba9876543210",
                now_ms
            )?);
            assert!(
                !evidence::solo_writer_active(db, "ann", boot, now_ms + 30_000)?,
                "the lease ran out"
            );
            db.execute("DELETE FROM reader_session", [])?;
            assert!(
                !evidence::solo_writer_active(db, "ann", boot, now_ms)?,
                "its session ended"
            );
            assert!(!evidence::shared_writer_active(db, "ann", boot, now_ms)?);
            Ok::<_, Error>(())
        })
        .unwrap();
}
