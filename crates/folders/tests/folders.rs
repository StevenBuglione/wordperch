#![expect(
    clippy::unwrap_used,
    reason = "failed setup or filesystem operations must fail the fixture"
)]

use std::fs;
use std::os::unix::fs::symlink;
use std::time::Instant;
use wordperch_folders::Folders;
use wordperch_folders_api::{Correction, Folders as _, Job};
use wordperch_store::{Connection, Store, migrations};

const BOOK: &[u8] = include_bytes!("../../../tests/fixtures/ebooks/orchard.epub");

fn fixture(writable: bool) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("inbox")).unwrap();
    fs::create_dir(root.join("Books")).unwrap();
    let path = root.join("db");
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch("INSERT INTO library_connection(id,base_url) VALUES('source','folder:Books');
        INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at) VALUES('source','f','Books','folder',1,X'',0)").unwrap();
    drop(db);
    let store = Store::open(path).unwrap();
    store
        .write(|db| {
            Folders::connect(
                db,
                Job {
                    root,
                    connection: "source",
                },
                "Books",
                writable,
            )
        })
        .unwrap();
    (dir, store)
}

#[test]
fn import_is_reviewed_and_read_only_mounts_stay_untouched() {
    let (dir, store) = fixture(false);
    let root = dir.path();
    let job = Job {
        root,
        connection: "source",
    };
    for name in ["../file.epub", "a/file.epub", ".partial.epub", "a.zip", "/etc/passwd"] {
        assert!(Folders::upload(root, name, BOOK).is_err());
    }
    assert!(Folders::upload(root, "broken.epub", BOOK.get(..50).unwrap()).is_err());
    assert!(Folders::inbox(root).unwrap().is_empty());
    Folders::upload(root, "file.epub", BOOK).unwrap();
    assert!(Folders::upload(root, "file.epub", BOOK).is_err());
    let item = Folders::inbox(root).unwrap().pop().unwrap();
    assert!(
        store
            .read(|db| Folders::accept(db, job, &item.name, &item.stamp))
            .is_err()
    );
    assert!(!root.join("Books/file.epub").exists());
    assert_eq!(Folders::inbox(root).unwrap().len(), 1);
}

#[test]
fn import_move_correction_and_missing_mount_preserve_the_original_entry() {
    let (dir, store) = fixture(true);
    let root = dir.path();
    let job = Job {
        root,
        connection: "source",
    };
    Folders::upload(root, "first.epub", BOOK).unwrap();
    let item = Folders::inbox(root).unwrap().pop().unwrap();
    assert!(store.read(|db| Folders::accept(db, job, &item.name, "wrong")).is_err());
    store
        .read(|db| Folders::accept(db, job, &item.name, &item.stamp))
        .unwrap();
    assert!(Folders::inbox(root).unwrap().is_empty());
    assert_eq!(Folders::scan(&store, job, 10, 100).unwrap().indexed, 1);
    let list = || store.read(|db| Folders::list(db, "source")).unwrap();
    let first = list().pop().unwrap();
    assert!(first.metadata.words > 0);
    let correction = Correction {
        title: "Edited".into(),
        authors: vec!["Author".into()],
        series: Some("Series".into()),
    };
    store
        .write(|db| Folders::correct(db, "source", &first.id, Some(&correction), 101))
        .unwrap();
    fs::rename(root.join("Books/first.epub"), root.join("Books/moved.epub")).unwrap();
    assert_eq!(Folders::scan(&store, job, 10, 102).unwrap().removed, 0);
    let moved = list().pop().unwrap();
    assert_eq!(first.id, moved.id);
    assert_eq!(moved.metadata.title, "Edited");
    assert!(store.read(|db| Folders::content(db, job, &first.id, 10)).is_err());
    assert!(store.read(|db| Folders::content(db, job, &first.id, 10_000)).is_ok());
    fs::rename(root.join("Books"), root.join("Away")).unwrap();
    fs::create_dir(root.join("Books")).unwrap();
    assert!(Folders::scan(&store, job, 10, 103).is_err());
    assert_eq!(list().len(), 1);
    fs::remove_dir(root.join("Books")).unwrap();
    fs::rename(root.join("Away"), root.join("Books")).unwrap();
    fs::remove_file(root.join("Books/moved.epub")).unwrap();
    assert_eq!(Folders::scan(&store, job, 10, 104).unwrap().removed, 1);
    assert!(list().is_empty());
    fs::write(root.join("Books/moved.epub"), BOOK).unwrap();
    assert_eq!(Folders::scan(&store, job, 10, 105).unwrap().indexed, 1);
    assert_eq!(list().pop().unwrap().id, first.id);
}

#[test]
fn resume_after_restart_skips_unchanged_files_and_excludes_links() {
    let (dir, store) = fixture(false);
    let root = dir.path();
    let job = Job {
        root,
        connection: "source",
    };
    let books = root.join("Books");
    symlink(root.join("inbox"), books.join("alias")).unwrap();
    symlink(root.join("db"), books.join("outside.epub")).unwrap();
    for n in 0..1000 {
        fs::write(books.join(format!("{n:04}.epub")), BOOK).unwrap();
    }
    let now = Instant::now();
    let initial = Folders::scan(&store, job, 19, 50).unwrap();
    assert_eq!(initial.remaining, 981);
    drop(store);
    let store = Store::open(root.join("db")).unwrap();
    let next = Folders::scan(&store, job, 1000, 51).unwrap();
    assert_eq!(next.indexed, 981);
    let elapsed = now.elapsed();
    let again = Instant::now();
    let same = Folders::scan(&store, job, 1000, 52).unwrap();
    assert_eq!(same.unchanged, 1000);
    assert_eq!(same.indexed, 0);
    eprintln!(
        "1,000 EPUBs, including restart: {elapsed:?}. Repeat: {:?}",
        again.elapsed()
    );
    assert_eq!(store.read(|db| Folders::list(db, "source")).unwrap().len(), 1000);
}
