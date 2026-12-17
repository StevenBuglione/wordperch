//! Storing a prepared edition, carrying the reader over to it, and writing a `-2` PDF place through to `-1`, against
//! the real schema.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use wordperch_content::blocks::reading_blocks;
use wordperch_domain::reading::checkpoint::CheckpointRequest;
use wordperch_reading::position::{self, Saved};
use wordperch_reading::prepared::{self, Contents, Section};
use wordperch_store::{DATABASE_FILE, Store, migrations};

const NOW: i64 = 1_772_625_600;
const DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000001";
const HREF: &str = "pdf-pages-0002-0003";
const TEXT: &str = "Nobody remembered the tower. In winter the clock ran slow.";
const HEADER: &str = "The Tide Clock\n\n";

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
         INSERT INTO library_series(id) VALUES('book');",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

fn section(href: &str, text: &str) -> Section {
    use sha2::Digest as _;
    Section {
        href: href.into(),
        text: text.into(),
        sha256: wordperch_content::blocks::hex(&sha2::Sha256::digest(text.as_bytes())),
    }
}

/// Stores an edition of `book` with one section, as the front door does when it prepares it.
fn stored(db: &Connection, id: &str, version: &str, text: &str) -> String {
    let sections = [section(HREF, text)];
    let blocks = reading_blocks(sections.iter().map(|s| (s.href.as_str(), s.text.as_str())));
    let contents = Contents {
        sections: &sections,
        blocks: &blocks,
        metadata: r#"{"title":"The Tide Clock"}"#,
    };
    prepared::store(db, id, "book", DIGEST, version, &contents).unwrap()
}

fn place(db: &Connection, edition: &str) -> Option<(String, i32, i32)> {
    db.query_row(
        "SELECT href, utf16_offset, revision FROM reading_checkpoint WHERE principal_id='ann' AND edition_id=?",
        [edition],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .ok()
}

fn offset(text: &str, words: &str) -> i32 {
    i32::try_from(text[..text.find(words).unwrap()].encode_utf16().count()).unwrap()
}

#[test]
fn an_edition_is_stored_once_and_reused_only_for_text_read_the_current_way() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let epub = stored(db, "first", "wp-epub-text-1", TEXT);
            assert_eq!(
                stored(db, "second", "wp-epub-text-1", TEXT),
                epub,
                "INSERT OR IGNORE keeps the first ID"
            );
            assert_eq!(
                prepared::prepared_from(db, "book", DIGEST)?,
                Some((epub.clone(), "wp-epub-text-1".into()))
            );
            let blocks: i64 = db.query_row("SELECT count(*) FROM reading_block WHERE edition_id=?", [&epub], |r| {
                r.get(0)
            })?;
            assert!(blocks > 0);
            let fields: String =
                db.query_row("SELECT fields FROM edition_metadata WHERE edition_id=?", [&epub], |r| {
                    r.get(0)
                })?;
            assert_eq!(fields, r#"{"title":"The Tide Clock"}"#);
            db.execute(
                "UPDATE reading_edition SET text_version='wp-pdf-text-2' WHERE id=?",
                [&epub],
            )?;
            assert_eq!(
                prepared::prepared_from(db, "book", DIGEST)?,
                None,
                "a PDF is read again"
            );
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

/// The reader's place on Kotlin's `-1` text comes to the front door's `-2` text on the same words, and every place
/// saved on `-2` is written back to `-1` while it exists, so a rollback to a build without the guard opens there.
#[test]
fn a_place_on_pdf_text_2_is_written_through_to_pdf_text_1() {
    let (_dir, store) = store();
    let shifted = format!("{HEADER}{TEXT}");
    store
        .write(|db| {
            let one = stored(db, "one", "wp-pdf-text-1", TEXT);
            let request = |text: &str, words: &str| CheckpointRequest {
                href: HREF.into(),
                offset: offset(text, words),
                device: None,
            };
            let Saved::Saved(_) = position::save(db, "ann", &one, "op-one-0000000001", 0, &request(TEXT, "Nobody"))?
            else {
                panic!("the first place is saved");
            };
            db.execute(
                "UPDATE reading_checkpoint SET saved_at=? WHERE edition_id=?",
                params![NOW, one],
            )?;
            let two = stored(db, "two", "wp-pdf-text-2", &shifted);
            let carried = prepared::carry_places(db, "ann", "book", &two)?;
            assert!(!carried.lost_place);
            assert_eq!(
                place(db, &two).map(|p| (p.0, p.1)),
                Some((HREF.to_owned(), offset(&shifted, "Nobody")))
            );
            let before = place(db, &one).unwrap().2;
            let revision = place(db, &two).unwrap().2;
            let Saved::Saved(_) = position::save(
                db,
                "ann",
                &two,
                "op-two-0000000001",
                revision,
                &request(&shifted, "In winter"),
            )?
            else {
                panic!("the place on -2 is saved");
            };
            let written = place(db, &one).unwrap();
            assert_eq!((written.0.as_str(), written.1), (HREF, offset(TEXT, "In winter")));
            assert!(written.2 > before, "a device holding the old place is told it changed");
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

/// Without a `-1` edition of the file, and for any other text version, nothing is written anywhere else.
#[test]
fn only_pdf_text_2_writes_through_and_only_to_its_own_file() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let two = stored(db, "two", "wp-pdf-text-2", TEXT);
            let request = CheckpointRequest {
                href: HREF.into(),
                offset: offset(TEXT, "In winter"),
                device: None,
            };
            position::save(db, "ann", &two, "op-two-0000000001", 0, &request)?;
            let rows: i64 = db.query_row("SELECT count(*) FROM reading_checkpoint", [], |r| r.get(0))?;
            assert_eq!(rows, 1, "no -1 edition: only the place saved");
            db.execute(
                "INSERT INTO reading_edition VALUES('other','book',?,'wp-pdf-text-1')",
                ["f".repeat(64)],
            )?;
            let epub = stored(db, "epub", "wp-epub-text-1", TEXT);
            prepared::write_through(db, "ann", &two)?;
            position::save(db, "ann", &epub, "op-epub-000000001", 0, &request)?;
            assert_eq!(place(db, "other"), None, "another file's -1 edition is left alone");
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

/// The originals' rows as preparing and eviction keep them: a file on disk without a row joins as the least
/// recently read, the least recently read goes first, a protected one never, and one read since it was chosen stays.
#[test]
fn originals_are_evicted_least_recently_read_first() {
    use wordperch_library::offline;
    let (dir, store) = store();
    let originals = dir.path().join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let (old, new, kept) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
    store
        .write(|db| {
            for (id, sha) in [("e1", &old), ("e2", &new), ("e3", &kept)] {
                db.execute(
                    "INSERT INTO reading_edition VALUES(?,'book',?,'wp-epub-text-1')",
                    params![id, sha],
                )?;
                std::fs::write(offline::original(&originals, sha), b"book").unwrap();
            }
            offline::kept(db, &new, 4, NOW)?;
            offline::kept(db, &kept, 4, NOW - 10)?;
            offline::reconcile(db, &originals, NOW)?;
            assert_eq!(offline::used(db)?, 12, "the original without a row joins");
            let protected = std::collections::HashSet::from([kept.clone()]);
            let candidates = offline::candidates(db, &protected)?;
            assert_eq!(
                candidates.iter().map(|c| c.sha256.as_str()).collect::<Vec<_>>(),
                [old.as_str(), new.as_str()]
            );
            offline::read(db, &new, NOW + 120)?;
            assert!(offline::evict(db, &candidates[0], NOW)?);
            assert!(!offline::evict(db, &candidates[1], NOW)?, "read since it was chosen");
            assert_eq!(offline::used(db)?, 8);
            std::fs::remove_file(offline::original(&originals, &new)).unwrap();
            offline::reconcile(db, &originals, NOW)?;
            assert_eq!(offline::used(db)?, 4, "a file gone is marked evicted");
            assert_eq!(offline::copy(db, "book", &originals)?.map(|c| c.1), Some(kept.clone()));
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}
