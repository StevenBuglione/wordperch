//! #11, the port of the Kotlin server's `WritesSinceTest`: readers keep writing after a snapshot, the server is
//! rolled back to it, and `backup export-since` and `backup import-writes` carry their later writes over. Where the
//! restored server changed the same thing again, the newer value stays.
//!
//! The library is the synthetic two-reader one `continuity.rs` walks (`common/readers.rs`), built one migration at a
//! time as Kotlin's `ReaderHistory.build` builds it, and restored with `snapshot::restore` (`backup restore`).
//! `tests/integration/writes_since.py` checks the same commands across the two servers: each imports what the other
//! exported, with the same rows as the result.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

#[path = "common/readers.rs"]
#[allow(dead_code, reason = "this test reads the facts, not the table lists")]
mod readers;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_store::writes::{Counts, ImportedWrites, WritesError, export_since, import_writes};
use wordperch_store::{DATABASE_FILE, Migrator, Store, migrate, migrations, snapshot};

/// What readers do on the promoted server after the snapshot.
const AFTER_SNAPSHOT: &[&str] = &[
    "UPDATE reading_checkpoint SET utf16_offset=200, revision=6, saved_at=1700002000, saved_by='phone' WHERE principal_id='alice'",
    "UPDATE confirmed_reading_range SET end_utf16=200 WHERE principal_id='alice'",
    "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
        VALUES('note-9', 'bob', 'night', 'night-e', 'c2.xhtml', 6, 14, 'crossing', 'Who is waiting?', 2, 1700002001, 1700002001)",
    "UPDATE reader_note SET body='Colder.', revision=2, updated_at=1700002002 WHERE id='note-2'",
    "UPDATE reader_note SET body='First light, gulls, then bells.', revision=3, updated_at=1700002003 WHERE id='note-1'",
    "DELETE FROM reader_note WHERE id='highlight-1'",
    "INSERT INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
        VALUES('note-2', 1, 'bob', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2, 'edit', NULL, 1700002002)",
    "DELETE FROM reader_bookmark WHERE id='bookmark-1'",
    "INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
        VALUES('bookmark-2', 'bob', 'night', 'night-e', 'c2.xhtml', 12, 'Night crossing', 2, 1700002004)",
    "DELETE FROM reader_book_mark WHERE principal_id='alice' AND mark='next'",
    "INSERT INTO reader_book_mark VALUES('bob', 'night', 'finished', 1700002005)",
    "INSERT INTO reader_finish_event VALUES('bob', 'night', 1700002005, 'mark')",
    "INSERT INTO reader_book_rating VALUES('alice', 'harbor', 'liked', 1700002006)",
    "UPDATE reader_study SET revision=3, state='{\"phase\":\"done\",\"answered\":5}' WHERE principal_id='alice'",
    "UPDATE ai_card_review SET revision=3, streak=3, due_at=1700172800 WHERE note_id='card-1'",
    "DELETE FROM note_draft WHERE id='draft-1'",
    // A book that arrived after the snapshot: the rolled-back server has never heard of it.
    "INSERT INTO library_series VALUES('storm')",
    "INSERT INTO library_copy VALUES('storm', 'storm', 'kavita', '3', '0', 'origin', 1700002007, NULL)",
    "INSERT INTO reading_edition VALUES('storm-e', 'storm', 'cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc', 'epub-text-v1')",
    "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
        VALUES('note-storm', 'alice', 'storm', 'storm-e', 's1.xhtml', 0, 4, 'Wind', 'New book.', 1, 1700002008, 1700002008)",
];

fn exported_at() -> String {
    "2026-12-18T09:00:00.123456789Z".to_owned()
}

/// A connection as the store's: foreign keys on.
fn open(state: &Path) -> Connection {
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db
}

/// Kotlin's `ReaderHistory.build`: the whole history written into a new database at `state`, one migration at a
/// time. Returns the newest schema.
fn build(state: &Path, assets: &Path) -> u64 {
    let mut newest = 0;
    for migration in migrations() {
        Migrator::new(state, assets).target(&migration.version).run().unwrap();
        newest = migration.version.as_str().parse().unwrap();
        readers::write(&open(state), newest);
    }
    newest
}

/// A server and its database: `migrate` is the Kotlin `Store`'s start, which writes the installation row.
fn store(state: &Path, assets: &Path) -> Store {
    migrate(state, assets).unwrap();
    Store::open(state.join(DATABASE_FILE)).unwrap()
}

struct Rollback {
    _dir: tempfile::TempDir,
    root: PathBuf,
    promoted: PathBuf,
    snapshot: PathBuf,
    restored: Store,
    newest: u64,
}

impl Rollback {
    fn restored(&self) -> Connection {
        open(&self.root.join("restored"))
    }
}

fn rollback() -> Rollback {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let promoted = root.join("promoted");
    let newest = build(&promoted, &root.join("assets"));
    let server = store(&promoted, &root.join("assets"));
    let snapshot = root.join("snapshot");
    snapshot::write(&server, &snapshot, None, &mut |_, _| true, &exported_at).unwrap();
    let db = open(&promoted);
    for sql in AFTER_SNAPSHOT {
        db.execute_batch(sql).unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    snapshot::restore(&snapshot, &root.join("restored"), migrations()).unwrap();
    let restored = store(&root.join("restored"), &root.join("restored-assets"));
    Rollback {
        _dir: dir,
        root,
        promoted,
        snapshot,
        restored,
        newest,
    }
}

fn counts(list: &[(&str, usize)]) -> Counts {
    list.iter().map(|(name, count)| ((*name).to_owned(), *count)).collect()
}

#[test]
fn writes_after_a_snapshot_survive_a_rollback() {
    let run = rollback();
    // Readers carry on with the restored server before the import: Alice edits a note again and saves an older place.
    let restored = run.restored();
    restored
        .execute_batch("UPDATE reader_note SET body='Rewritten after the rollback.', revision=2, updated_at=1700009999 WHERE id='note-1'")
        .unwrap();
    restored
        .execute_batch("UPDATE reading_checkpoint SET utf16_offset=150, revision=6, saved_at=1700001500 WHERE principal_id='alice'")
        .unwrap();

    let file = run.root.join("writes.json");
    let writes = export_since(&run.promoted, &run.snapshot, &file, &exported_at).unwrap();
    assert_eq!(u64::try_from(writes.snapshot_schema).unwrap(), run.newest);
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(writes.kind("places").unwrap().changed.len(), 1);
    let removed: Vec<_> = writes
        .kind("notes")
        .unwrap()
        .removed
        .iter()
        .map(|row| row["id"].clone())
        .collect();
    assert_eq!(removed, ["highlight-1"]);

    let result = import_writes(&run.restored, &file).unwrap();
    assert_eq!(result.kept_newer, counts(&[("notes", 1)]));
    assert_eq!(result.skipped, counts(&[("notes: its book is not on this server", 1)]));
    assert_eq!(
        result.removed,
        counts(&[("notes", 1), ("drafts", 1), ("bookmarks", 1), ("book marks", 1)])
    );

    let promoted = open(&run.promoted);
    let mut expected = readers::read(&promoted, run.newest);
    let now = readers::read(&restored, run.newest);
    // The note edited again after the rollback keeps that edit; the note on the unknown book stays behind.
    let notes = "notes and highlights";
    let edited = now[notes]
        .iter()
        .find(|row| row[0].as_deref() == Some("note-1"))
        .unwrap()
        .clone();
    let kept: Vec<_> = expected[notes]
        .iter()
        .filter(|row| row[0].as_deref() != Some("note-storm"))
        .map(|row| {
            if row[0].as_deref() == Some("note-1") {
                edited.clone()
            } else {
                row.clone()
            }
        })
        .collect();
    expected.insert(notes, kept);
    expected.insert("note revisions", now["note revisions"].clone());
    expected
        .get_mut("books")
        .unwrap()
        .retain(|row| row[0].as_deref() != Some("storm"));
    expected
        .get_mut("editions")
        .unwrap()
        .retain(|row| row[0].as_deref() != Some("storm-e"));
    let revisions = "SELECT * FROM reader_note_revision ORDER BY 1, 2";
    assert_eq!(readers::rows(&promoted, revisions), readers::rows(&restored, revisions));
    for (name, rows) in &expected {
        assert_eq!(Some(rows), now.get(name), "the reader's {name}");
    }
    let text = |sql| readers::rows(&restored, sql);
    assert_eq!(
        text("SELECT body FROM reader_note WHERE id='note-1'"),
        [[Some("Rewritten after the rollback.".to_owned())]]
    );
    assert_eq!(
        text("SELECT utf16_offset, saved_at, saved_by FROM reading_checkpoint WHERE principal_id='alice'"),
        [["200", "1700002000", "phone"].map(|v| Some(v.to_owned()))]
    );
    assert_eq!(text("PRAGMA foreign_key_check"), readers::Rows::new());

    // A second import changes nothing.
    let again = ImportedWrites {
        kept_newer: counts(&[("notes", 1)]),
        skipped: counts(&[("notes: its book is not on this server", 1)]),
        ..ImportedWrites::default()
    };
    assert_eq!(import_writes(&run.restored, &file).unwrap(), again);
    assert_eq!(now, readers::read(&restored, run.newest));
}

#[test]
fn writes_only_go_back_to_their_own_installation() {
    let run = rollback();
    let file = run.root.join("writes.json");
    export_since(&run.promoted, &run.snapshot, &file, &exported_at).unwrap();
    let again = export_since(&run.promoted, &run.snapshot, &file, &exported_at);
    assert!(
        matches!(again, Err(WritesError::Check(ref m)) if m == "Choose a new file for the writes."),
        "{again:?}"
    );

    let other_state = run.root.join("other");
    let other = store(&other_state, &run.root.join("other-assets"));
    let before = readers::read(&open(&other_state), run.newest);
    let refusal = import_writes(&other, &file).unwrap_err();
    assert_eq!(refusal.to_string(), "These writes come from another installation.");
    assert_eq!(before, readers::read(&open(&other_state), run.newest));

    let other_snapshot = run.root.join("other-snapshot");
    snapshot::write(&other, &other_snapshot, None, &mut |_, _| true, &exported_at).unwrap();
    let mixed = run.root.join("mixed.json");
    let refusal = export_since(&run.promoted, &other_snapshot, &mixed, &exported_at).unwrap_err();
    assert_eq!(refusal.to_string(), "The snapshot belongs to another installation.");
    assert!(!mixed.exists());
}

#[test]
fn a_household_snapshot_or_a_bare_database_file_works_too() {
    let run = rollback();
    let household = run.root.join("household/data/state");
    fs::create_dir_all(&household).unwrap();
    fs::copy(run.snapshot.join(DATABASE_FILE), household.join(DATABASE_FILE)).unwrap();
    let export = |snapshot: &Path, name: &str| {
        export_since(&run.promoted, snapshot, &run.root.join(name), &exported_at).unwrap()
    };
    let via_household = export(&run.root.join("household"), "a.json");
    let via_file = export(&household.join(DATABASE_FILE), "b.json");
    assert_eq!(via_household.kinds, via_file.kinds);
    assert_eq!(export(&run.snapshot, "c.json").kinds, via_file.kinds);
}

fn message<T: std::fmt::Debug>(result: Result<T, WritesError>) -> String {
    result.unwrap_err().to_string()
}

/// Kotlin's checks before it reads anything, with its messages, and a file it would not read.
#[test]
fn refusals_name_what_is_wrong() {
    let run = rollback();
    let empty = run.root.join("empty");
    fs::create_dir(&empty).unwrap();
    assert_eq!(
        message(export_since(
            &empty,
            &run.snapshot,
            &run.root.join("x.json"),
            &exported_at
        )),
        format!("No WordPerch database in {}.", empty.display())
    );
    assert_eq!(
        message(export_since(
            &run.promoted,
            &empty,
            &run.root.join("x.json"),
            &exported_at
        )),
        "Name a snapshot folder or its database file."
    );
    fs::write(run.snapshot.join("manifest.json"), "{}").unwrap();
    assert_eq!(
        message(export_since(
            &run.promoted,
            &run.snapshot,
            &run.root.join("x.json"),
            &exported_at
        )),
        "Invalid database backup manifest."
    );
    assert!(!run.root.join("x.json").exists());

    let file = run.root.join("writes.json");
    assert_eq!(
        message(import_writes(&run.restored, &file)),
        "Name the writes file that export-since made."
    );
    fs::write(&file, "").unwrap();
    assert_eq!(
        message(import_writes(&run.restored, &file)),
        "Name the writes file that export-since made."
    );
    let installation = readers::rows(&run.restored(), "SELECT id FROM installation")[0][0]
        .clone()
        .unwrap();
    let writes = |format: i32, rows: &str| {
        format!(
            r#"{{"format":{format},"installation":"{installation}","snapshotSchema":84,"sourceSchema":84,"exportedAt":"x","kinds":{{"places":{{"changed":[{rows}]}}}}}}"#
        )
    };
    fs::write(&file, writes(2, "")).unwrap();
    assert_eq!(
        message(import_writes(&run.restored, &file)),
        "This build reads writes format 1, not 2."
    );
    // A value no column holds stops the whole import, and nothing is written.
    let before = readers::read(&run.restored(), run.newest);
    fs::write(&file, writes(1, r#"{"principal_id":"alice","edition_id":true}"#)).unwrap();
    assert_eq!(
        message(import_writes(&run.restored, &file)),
        "Unexpected value true in the writes file."
    );
    fs::write(&file, writes(1, r#"{"principal_id":"alice","href":"c1.xhtml"}"#)).unwrap();
    assert_eq!(
        message(import_writes(&run.restored, &file)),
        "Key edition_id is missing in the map."
    );
    assert_eq!(before, readers::read(&run.restored(), run.newest));
}

/// A row the database refuses is skipped with SQLite's reason, and the rest of the import goes on.
#[test]
fn a_refused_row_is_skipped_with_the_reason() {
    let run = rollback();
    let installation = readers::rows(&run.restored(), "SELECT id FROM installation")[0][0]
        .clone()
        .unwrap();
    let file = run.root.join("writes.json");
    let text = format!(
        r#"{{"format":1,"installation":"{installation}","snapshotSchema":84,"sourceSchema":84,"exportedAt":"x","unknown":{{}},"kinds":{{}}}}"#
    );
    fs::write(&file, &text).unwrap();
    assert!(
        import_writes(&run.restored, &file).is_err(),
        "an unknown field is refused, as kotlinx refuses it"
    );
    let rows = r#"{"id":"bad-goal","principal_id":"alice","book_id":"harbor","edition_id":"harbor-e","href":"c1.xhtml",
        "utf16_offset":-1,"excerpt":"x","chapter":1,"created_at":1},
        {"id":"good","principal_id":"alice","book_id":"harbor","edition_id":"harbor-e","href":"c1.xhtml",
        "utf16_offset":99,"excerpt":"Dawn","chapter":null,"created_at":2,"not_a_column":"ignored"}"#;
    let text = format!(
        r#"{{"format":1,"installation":"{installation}","snapshotSchema":84,"sourceSchema":84,"exportedAt":"x",
        "kinds":{{"bookmarks":{{"changed":[{rows}]}},"reading goals":{{"changed":[{{"principal_id":"alice","books_per_year":0,"revision":9,"updated_at":1}}]}},
        "unknown kind":{{}}}}}}"#
    );
    fs::write(&file, text).unwrap();
    let result = import_writes(&run.restored, &file).unwrap();
    assert_eq!(result.applied, counts(&[("bookmarks", 2)]));
    assert_eq!(
        result.skipped,
        counts(&[(
            "reading goals: refused by the database (CHECK constraint failed: books_per_year IS NULL OR books_per_year BETWEEN 1 AND 1000)",
            1
        )])
    );
}
