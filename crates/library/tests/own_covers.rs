#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::Connection;
use wordperch_library::Library;
use wordperch_library_api::cover_checks::{CoverChecks as _, CoverState};
use wordperch_library_api::own_covers::{OwnCovers, Picture, Seen, Target};
use wordperch_library_api::own_details::OwnDetails;
use wordperch_store::migrations;

const SEED: &str = "
INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'https://library.invalid'), ('member-attic', NULL, 'https://attic.invalid');
INSERT INTO library_active_source VALUES(1, 'c1');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1),('ben','c1',2,'Ben',x'01',1);
INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at) VALUES('member-attic','attic','The attic','kavita',1,x'01',0);
INSERT INTO library_series(id) VALUES('lantern');
INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at) VALUES
    ('lantern','lantern','c1','1','11','origin',0),('attic','lantern','member-attic','2','22','identifier',0);
INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, book_count, seen) VALUES
    ('c1','1','1','Lantern','lantern','2026-01-01','2026-01-01',1,1),('member-attic','2','1','Lantern','lantern','2026-01-01','2026-01-01',1,1);
INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title, pages, added_at) VALUES
    ('c1','1','11','lantern','lantern',0,'Lantern','lantern',40,'2026-01-01'),
    ('member-attic','2','22','attic','lantern',0,'Lantern','lantern',40,'2026-01-01');
";

fn library() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

fn seen<'a>(principal: &'a str, copy: &'a str) -> Seen<'a> {
    Seen {
        principal,
        book: "lantern",
        copy,
    }
}

fn shared(copy: &str) -> Target {
    Target {
        copy: copy.to_owned(),
        private: false,
    }
}

fn state(db: &Connection) -> Option<CoverState> {
    Library::cover_states(db, "ben", &["lantern"])
        .unwrap()
        .remove("lantern")
}

#[test]
fn a_cover_chosen_in_one_library_shows_in_every_library_that_has_the_book() {
    let db = library();
    let picture = Picture {
        version: "red",
        bytes: b"a red lamp",
    };
    Library::choose(&db, &shared("lantern"), Some(picture), "ann", 1).unwrap();
    let version = |copy: &str| {
        Library::shown(&db, seen("ben", copy))
            .unwrap()
            .map(|cover| cover.version)
    };
    for copy in ["lantern", "attic"] {
        assert_eq!(version(copy), Some(Some("red".to_owned())), "{copy}");
    }
    assert_eq!(state(&db), None);
    Library::choose(&db, &shared("attic"), None, "ben", 2).unwrap();
    for copy in ["lantern", "attic"] {
        assert_eq!(version(copy), Some(None), "{copy}");
    }
    assert_eq!(state(&db), Some(CoverState::None));
    let kept: i64 = db
        .query_row("SELECT count(*) FROM own_cover", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, 1);
    <Library as OwnCovers<_>>::take_back(&db, &shared("lantern")).unwrap();
    assert_eq!(version("attic"), None);
    assert_eq!(state(&db), None);
}

#[test]
fn a_library_is_called_what_people_call_it_and_the_first_one_is_kavita() {
    let db = library();
    for (copy, name) in [("lantern", "Kavita"), ("attic", "The attic")] {
        assert_eq!(Library::beneath(&db, copy).unwrap().unwrap().library, name);
        assert_eq!(<Library as OwnDetails<_>>::details(&db, copy).unwrap().library, name);
    }
}
