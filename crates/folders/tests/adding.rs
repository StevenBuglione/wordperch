#![expect(
    clippy::unwrap_used,
    reason = "failed setup or filesystem operations must fail the fixture"
)]

use std::path::Path;

use wordperch_folders::Folders;
use wordperch_folders_api::adding::{Added, Adding as _, Announcement, At, Audience, OPEN_LIMIT, Part, Places, State};
use wordperch_store::{Connection, Error, Store, migrations};

const GIB: u64 = 1024 * 1024 * 1024;
const DAY: i64 = 86_400;

struct Shelf {
    _dir: tempfile::TempDir,
    store: Store,
    places: Places,
}

fn shelf() -> Shelf {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "INSERT INTO library_connection(id,base_url) VALUES('source','folder:Books');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
           VALUES('bea','source',1,'Bea',X'',1),('carl','source',2,'Carl',X'',1);",
    )
    .unwrap();
    Shelf {
        places: Places {
            originals: dir.path().join("originals"),
            adding: dir.path().join("adding"),
        },
        store: Store::open(path).unwrap(),
        _dir: dir,
    }
}

impl Shelf {
    fn at<'a>(&'a self, reader: &'a str, now: i64) -> At<'a> {
        At {
            places: &self.places,
            reader,
            now,
        }
    }

    fn announce(&self, reader: &str, key: &str, bytes: u64, free: u64) -> Result<Added, Error> {
        let file = Announcement {
            key,
            name: "a.epub",
            bytes,
            sha256: None,
            audience: Audience::Private,
        };
        self.store
            .write(|tx| Folders::announce(tx, self.at(reader, 1), file, None, free))
    }

    fn unfinished(&self) -> usize {
        std::fs::read_dir(&self.places.adding).map_or(0, Iterator::count)
    }
}

fn refused(result: Result<Added, Error>) -> &'static str {
    let refusal = result.unwrap_err();
    let Error::Failure(code) = refusal else {
        unreachable!("{refusal:?}");
    };
    code
}

#[test]
fn room_is_kept_for_the_database_and_what_was_announced_before() {
    let shelf = shelf();
    let small = 10 * 1024 * 1024;
    assert_eq!(refused(shelf.announce("bea", "file-0001", small, GIB)), "no_space");
    let first = shelf.announce("bea", "file-0001", small, GIB + 2 * small).unwrap();
    assert_eq!(first.state, State::Uploading);
    assert_eq!(
        refused(shelf.announce("carl", "file-0001", small, GIB + 2 * small)),
        "no_space",
        "a file that is still to come has its room already"
    );
    shelf.announce("carl", "file-0001", small, GIB + 4 * small).unwrap();
    let part = Part {
        from: 0,
        bytes: b"0123",
    };
    let full = Folders::receive(&shelf.store, shelf.at("bea", 2), &first.id, part, 1024);
    assert_eq!(refused(full), "no_space");
}

#[test]
fn a_person_has_so_many_open_files_and_no_more() {
    let shelf = shelf();
    for n in 0..OPEN_LIMIT {
        shelf.announce("bea", &format!("file-{n:04}"), 10, 100 * GIB).unwrap();
    }
    assert_eq!(
        refused(shelf.announce("bea", "one-more-file", 10, 100 * GIB)),
        "too_many_uploads"
    );
    shelf.announce("carl", "one-more-file", 10, 100 * GIB).unwrap();
    shelf.announce("bea", "file-0000", 10, 100 * GIB).unwrap();
}

#[test]
fn an_unfinished_file_is_kept_for_seven_days() {
    let shelf = shelf();
    let open = shelf.announce("bea", "file-0001", 10, 100 * GIB).unwrap();
    let part = Part {
        from: 0,
        bytes: b"0123",
    };
    Folders::receive(&shelf.store, shelf.at("bea", 1), &open.id, part, 100 * GIB).unwrap();
    let items = |now| shelf.store.read(|db| Folders::items(db, shelf.at("bea", now))).unwrap();
    Folders::tidy(&shelf.store, &shelf.places, 7 * DAY, &|_, _| Ok(())).unwrap();
    assert_eq!((items(7 * DAY).len(), shelf.unfinished()), (1, 1));
    Folders::tidy(&shelf.store, &shelf.places, 7 * DAY + 2, &|_, _| Ok(())).unwrap();
    assert_eq!((items(7 * DAY + 2).len(), shelf.unfinished()), (0, 0));
}

#[test]
fn free_space_is_asked_of_the_nearest_folder_that_exists() {
    let shelf = shelf();
    assert!(Folders::free(&shelf.places.adding.join("not/yet")).unwrap() > 0);
    assert!(Folders::free(Path::new("nowhere-at-all")).is_err());
}

#[test]
fn an_upload_that_was_stopped_leaves_nothing_even_when_a_part_was_still_coming() {
    let shelf = shelf();
    let open = shelf.announce("bea", "file-0001", 10, 100 * GIB).unwrap();
    let part = |from, bytes| Part { from, bytes };
    Folders::receive(&shelf.store, shelf.at("bea", 1), &open.id, part(0, b"0123"), 100 * GIB).unwrap();
    shelf
        .store
        .write(|tx| Folders::remove(tx, shelf.at("bea", 2), &open.id))
        .unwrap();
    assert_eq!(shelf.unfinished(), 0);
    let late = Folders::receive(&shelf.store, shelf.at("bea", 3), &open.id, part(4, b"45"), 100 * GIB);
    assert!(late.is_err());
    assert_eq!(shelf.unfinished(), 0);
}
