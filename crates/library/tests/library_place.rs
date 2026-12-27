#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::Connection;
use wordperch_core::reading::kavita::ProgressLocator;
use wordperch_library::Library;
use wordperch_library_api::catalog::query::{Scope, View};
use wordperch_library_api::catalog::states::{BookState, LibraryProgress, LivePlace, States as _};
use wordperch_library_api::home::cinema::Book;
use wordperch_store::migrations;

const SEED: &str = "
INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'https://library.invalid'), ('member-attic', NULL, 'https://attic.invalid');
INSERT INTO library_active_source VALUES(1, 'c1');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at) VALUES('member-attic','attic','The attic','kavita',1,x'01',0);
INSERT INTO library_series(id) VALUES('lantern'),('harbour');
INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at) VALUES
    ('lantern','lantern','c1','1','11','origin',0),('harbour','harbour','member-attic','2','22','origin',0);
INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, book_count, seen) VALUES
    ('c1','1','1','Lantern','lantern','2026-01-01','2026-01-01',1,1),('member-attic','2','1','Harbour','harbour','2026-01-01','2026-01-01',1,1);
INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title, pages, added_at) VALUES
    ('c1','1','11','lantern','lantern',0,'Lantern','lantern',40,'2026-01-01'),
    ('member-attic','2','22','harbour','harbour',0,'Harbour','harbour',100,'2026-01-01');
";

fn library() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

fn reading(db: &Connection, book: &str, pages_read: i32, at: &str) {
    db.execute(
        "INSERT INTO catalog_progress(principal_id,connection_id,upstream_series,upstream_chapter,pages_read,last_read_at)
         SELECT 'ann',connection_id,upstream_series,upstream_chapter,?2,?3 FROM catalog_book WHERE book_id=?1
         ON CONFLICT DO UPDATE SET pages_read=excluded.pages_read,last_read_at=excluded.last_read_at",
        rusqlite::params![book, pages_read, at],
    )
    .unwrap();
}

fn prepared(db: &Connection, book: &str, version: &str, lengths: impl IntoIterator<Item = usize>) -> String {
    let edition = format!("{book}-edition");
    db.execute(
        "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES(?,?,?,?)",
        [&edition, book, "sha", version],
    )
    .unwrap();
    for (i, length) in lengths.into_iter().enumerate() {
        db.execute(
            "INSERT INTO reading_resource VALUES(?,?,?,'sha')",
            rusqlite::params![edition, format!("c{i}"), "Words. ".repeat(length)],
        )
        .unwrap();
    }
    edition
}

fn opened(db: &Connection, book: &str, edition: &str, at: i64) {
    db.execute(
        "INSERT OR REPLACE INTO reader_open_edition(principal_id,book_id,edition_id,opened_at) VALUES('ann',?,?,?)",
        rusqlite::params![book, edition, at],
    )
    .unwrap();
}

fn uneven() -> impl Iterator<Item = usize> {
    std::iter::repeat_n(10, 10)
        .chain(std::iter::repeat_n(1_000, 20))
        .chain(std::iter::repeat_n(10, 10))
}

fn listed(db: &Connection, book: &str) -> BookState {
    let state = Library::reading_states(db, "ann", None).unwrap().remove(book).unwrap();
    same_alone(db);
    state
}

fn same_alone(db: &Connection) {
    let all = Library::reading_states(db, "ann", None).unwrap();
    for book in ["lantern", "harbour", "joined", "nothing"] {
        let alone = Library::reading_state(db, "ann", book, None).unwrap();
        assert_eq!(alone.as_ref(), all.get(book), "{book}");
    }
}

fn progress(db: &Connection, book: &str, edition: Option<&str>) -> LibraryProgress {
    Library::library_progress(db, "ann", book, edition, None, None)
        .unwrap()
        .unwrap()
}

fn at(progress: &LibraryProgress) -> (&str, i32) {
    let found = progress.found.as_ref().unwrap();
    (found.place.href.as_str(), found.place.offset)
}

#[test]
fn a_book_not_opened_here_is_started_in_its_library_and_has_no_place() {
    let db = library();
    reading(&db, "lantern", 16, "2026-12-01T10:00:00");
    reading(&db, "harbour", 41, "2026-12-01T10:00:00");
    let lantern = listed(&db, "lantern");
    assert_eq!(lantern.started_in.as_deref(), Some("Kavita"));
    assert_eq!(
        (lantern.status, lantern.percent, lantern.estimate),
        ("reading", 40, false)
    );
    assert_eq!(listed(&db, "harbour").started_in.as_deref(), Some("The attic"));

    reading(&db, "lantern", 40, "2026-12-02T10:00:00");
    let finished = listed(&db, "lantern");
    assert_eq!((finished.status, finished.percent), ("finished", 100));
    assert_eq!((finished.started_in, finished.estimate), (None, false));
}

#[test]
fn every_screen_gives_the_percentage_of_the_text_before_the_opening_place() {
    let db = library();
    reading(&db, "lantern", 16, "2026-12-01T10:00:00");
    let edition = prepared(&db, "lantern", "wp-epub-text-1", uneven());
    opened(&db, "lantern", &edition, 5);
    let known = progress(&db, "lantern", Some(&edition));
    assert_eq!(at(&known), ("c16", 0));
    assert_eq!(known.percent, 30, "the library's own share is 40");
    assert_eq!((known.started_in(), known.estimate()), (None, true));

    let counted = known.found.as_ref().unwrap().position.word_count();
    assert!(counted.is_some_and(|count| count.left < count.whole), "{counted:?}");
    let state = listed(&db, "lantern");
    assert_eq!((state.percent, state.started_in, state.estimate), (30, None, true));
    assert_eq!(state.words, counted, "a list and Home count the same words left");
    let home = Book::cinema("lantern", "Lantern", "Books", None, String::new()).from_library(known);
    assert_eq!(
        (home.progress_percent, home.section_href.as_deref(), home.estimate),
        (30, Some("c16"), true)
    );
}

#[test]
fn text_prepared_without_an_opening_changes_nothing_shown() {
    let db = library();
    reading(&db, "lantern", 16, "2026-12-01T10:00:00");
    let before = listed(&db, "lantern");
    let standing = |edition: Option<&str>| {
        Library::library_standing(&db, "ann", "lantern", edition, None)
            .unwrap()
            .unwrap()
    };
    let unprepared = standing(None);
    let edition = prepared(&db, "lantern", "wp-epub-text-1", uneven());
    for at in [None, Some(0)] {
        if let Some(at) = at {
            opened(&db, "lantern", &edition, at);
        }
        let now = listed(&db, "lantern");
        assert_eq!(
            (now.status, now.percent, now.started_in.as_deref(), now.estimate),
            (before.status, before.percent, Some("Kavita"), false)
        );
        assert_eq!(standing(Some(&edition)), unprepared);
    }
    opened(&db, "lantern", &edition, 5);
    assert_eq!(standing(Some(&edition)), progress(&db, "lantern", Some(&edition)));
    assert_eq!((listed(&db, "lantern").percent, unprepared.percent), (30, 40));
}

#[test]
fn a_page_of_a_pdf_is_the_same_page_and_the_nearest_chapter_when_its_pages_are_not_known() {
    let db = library();
    reading(&db, "harbour", 41, "2026-12-01T10:00:00");
    let edition = prepared(&db, "harbour", "wp-pdf-text-2", [100, 6_000, 1_000]);
    opened(&db, "harbour", &edition, 5);
    assert_eq!(at(&progress(&db, "harbour", Some(&edition))), ("c1", 0));
    for page in 0..100 {
        db.execute(
            "INSERT INTO reading_page VALUES(?,?,'c1',?)",
            rusqlite::params![edition, page, page * 400],
        )
        .unwrap();
    }
    let known = progress(&db, "harbour", Some(&edition));
    assert_eq!(at(&known), ("c1", 16_000), "page 41 is the forty-first");
    assert_eq!(known.percent, listed(&db, "harbour").percent);
    db.execute("DELETE FROM reading_resource", []).unwrap();
    db.execute("DELETE FROM reading_edition", []).unwrap();
    let left: i64 = db
        .query_row("SELECT count(*) FROM reading_page", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0, "pages go with their edition");
}

#[test]
fn a_place_heard_while_opening_is_kept_and_other_screens_read_the_same_one() {
    let db = library();
    let edition = prepared(&db, "lantern", "wp-epub-text-1", std::iter::repeat_n(10, 40));
    db.execute(
        "UPDATE reading_resource SET text='One.' || char(10,10) || 'Two.' || char(10,10) || 'Three.' WHERE href='c20'",
        [],
    )
    .unwrap();
    let heard = ProgressLocator {
        section: Some(20),
        anchor: Some("//BODY/P[4]".into()),
        updated_at: Some("2026-12-03T10:00:00".into()),
    };
    let live = LivePlace {
        connection: "c1",
        place: &heard,
    };
    let opening = Library::library_progress(&db, "ann", "lantern", Some(&edition), Some(live), None)
        .unwrap()
        .unwrap();
    assert_eq!(at(&opening), ("c20", 12));
    assert_eq!(
        Library::library_progress(&db, "ann", "lantern", Some(&edition), None, None).unwrap(),
        None,
        "working out a place keeps nothing"
    );

    opened(&db, "lantern", &edition, 5);
    Library::keep_library_place(&db, "ann", "lantern", "11", live).unwrap();
    assert_eq!(progress(&db, "lantern", Some(&edition)), opening);
    assert_eq!(listed(&db, "lantern").percent, opening.percent);

    let unread = ProgressLocator {
        section: Some(0),
        ..ProgressLocator::default()
    };
    let nothing = LivePlace {
        connection: "c1",
        place: &unread,
    };
    Library::keep_library_place(&db, "ann", "lantern", "11", nothing).unwrap();
    assert_eq!(progress(&db, "lantern", Some(&edition)), opening);
}

#[test]
fn a_place_heard_for_the_only_book_of_a_series_is_kept_with_the_series() {
    let db = library();
    db.execute(
        "UPDATE catalog_book SET upstream_chapter='0' WHERE book_id='lantern'",
        [],
    )
    .unwrap();
    let edition = prepared(&db, "lantern", "wp-epub-text-1", std::iter::repeat_n(10, 40));
    let heard = ProgressLocator {
        section: Some(20),
        ..ProgressLocator::default()
    };
    let live = LivePlace {
        connection: "c1",
        place: &heard,
    };
    Library::keep_library_place(&db, "ann", "lantern", "11", live).unwrap();
    assert_eq!(at(&progress(&db, "lantern", Some(&edition))), ("c20", 0));

    assert_eq!(Library::only_chapter(&db, "c1", "lantern").unwrap(), None);
    Library::keep_only_chapter(&db, "c1", "lantern", "11").unwrap();
    assert_eq!(
        Library::only_chapter(&db, "c1", "lantern").unwrap().as_deref(),
        Some("11")
    );
    Library::keep_only_chapter(&db, "member-attic", "harbour", "22").unwrap();
    assert_eq!(
        Library::only_chapter(&db, "member-attic", "harbour").unwrap(),
        None,
        "a book of a longer series has its own"
    );
}

#[test]
fn the_newest_library_is_the_one_continued() {
    let db = library();
    db.execute("UPDATE catalog_book SET book_id='lantern' WHERE book_id='harbour'", [])
        .unwrap();
    db.execute_batch(
        "INSERT INTO catalog_progress(principal_id,connection_id,upstream_series,upstream_chapter,pages_read,last_read_at) VALUES
            ('ann','c1','1','11',16,'2026-12-01T10:00:00'),('ann','member-attic','2','22',70,'2026-12-02T10:00:00');",
    )
    .unwrap();
    assert_eq!(progress(&db, "lantern", None).library, "The attic");
    assert_eq!(listed(&db, "lantern").started_in.as_deref(), Some("The attic"));
    db.execute(
        "UPDATE catalog_progress SET last_read_at='2026-12-04T10:00:00' WHERE connection_id='c1'",
        [],
    )
    .unwrap();
    assert_eq!(progress(&db, "lantern", None).library, "Kavita");
    assert_eq!(listed(&db, "lantern").started_in.as_deref(), Some("Kavita"));
}

#[test]
fn a_place_saved_here_is_what_lists_show() {
    let db = library();
    reading(&db, "lantern", 39, "2026-12-09T10:00:00");
    let edition = prepared(&db, "lantern", "wp-epub-text-1", std::iter::repeat_n(10, 40));
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES('ann',?,'c4',0,1,7)",
        [&edition],
    )
    .unwrap();
    let state = listed(&db, "lantern");
    assert_eq!((state.percent, state.started_in, state.estimate), (10, None, false));
}

#[test]
fn one_book_alone_reads_the_same_as_among_all() {
    let db = library();
    same_alone(&db);
    reading(&db, "lantern", 12, "2026-01-02T10:00:00Z");
    reading(&db, "harbour", 100, "2026-01-03T10:00:00Z");
    same_alone(&db);
    let lantern = prepared(&db, "lantern", "wp-text-1", [10, 10, 10]);
    opened(&db, "lantern", &lantern, 5);
    same_alone(&db);
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES('ann',?,'c1',3,1,9)",
        [&lantern],
    )
    .unwrap();
    same_alone(&db);
    assert_eq!(listed(&db, "lantern").status, "reading");
    db.execute_batch(
        "INSERT INTO library_series(id) VALUES('joined');
         INSERT INTO work_alias(alias,work_id) VALUES('lantern','joined'),('harbour','joined');",
    )
    .unwrap();
    same_alone(&db);
    assert_eq!(listed(&db, "joined").status, "reading");
    db.execute_batch(
        "INSERT INTO reader_book_mark(principal_id,book_id,mark,at) VALUES('ann','joined','finished',7),('ann','nothing','next',8),('ann','harbour','finished',9);",
    )
    .unwrap();
    same_alone(&db);
    assert_eq!(listed(&db, "joined").percent, 100);
}

fn only(connection: &str) -> View {
    View {
        sources: vec![Scope {
            connection: connection.to_owned(),
            sections: vec!["1".to_owned()],
            age: None,
            listed: None,
        }],
        by_key: true,
    }
}

#[test]
fn a_place_is_told_only_within_the_libraries_asked_for() {
    let db = library();
    reading(&db, "lantern", 16, "2026-12-01T10:00:00");
    reading(&db, "harbour", 50, "2026-12-05T10:00:00");
    db.execute("UPDATE catalog_book SET book_id='lantern'", []).unwrap();
    let told = |within: Option<&View>| {
        let all = Library::reading_states(&db, "ann", within).unwrap().remove("lantern");
        assert_eq!(Library::reading_state(&db, "ann", "lantern", within).unwrap(), all);
        let standing = Library::library_standing(&db, "ann", "lantern", None, within).unwrap();
        let opened = Library::opened(&db, "ann", within).unwrap();
        assert_eq!(
            standing.as_ref().map(|at| at.percent),
            all.as_ref().map(|at| at.percent)
        );
        assert_eq!(standing.map(|at| at.at), opened.first().map(|(_, at)| *at));
        all.map(|state| (state.started_in.unwrap(), state.percent))
    };
    let (kavita, attic, elsewhere) = (only("c1"), only("member-attic"), only("elsewhere"));
    assert_eq!(told(None), Some(("The attic".to_owned(), 50)));
    assert_eq!(told(attic.limit()), Some(("The attic".to_owned(), 50)));
    assert_eq!(told(kavita.limit()), Some(("Kavita".to_owned(), 40)));
    assert_eq!(told(elsewhere.limit()), None);
}
