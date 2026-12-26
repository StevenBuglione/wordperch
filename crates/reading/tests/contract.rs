#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::{LibraryProgress, LivePlace};
use wordperch_library_api::events::Event;
use wordperch_library_api::inbox::Post;
use wordperch_library_api::notes::{self, Draft, Note};
use wordperch_library_api::shelves::{self, BooksChange, Listed, Shelf};
use wordperch_reading::Reading;
use wordperch_reading_api::library::Library;
use wordperch_reading_api::position::{Position as _, Stopped};
use wordperch_reading_api::reading_contract;
use wordperch_store::{Error, Result, Sqlite, migrations};

const SEED: &str = "
INSERT OR IGNORE INTO installation(singleton, id) VALUES(1, 'installation');
INSERT INTO library_connection(id, generation, base_url) VALUES
    ('former', 1, 'https://former.invalid'),
    ('source', 2, 'https://library.invalid');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'source');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('previous', 'former', 3, 'Cy', x'03', 1);
INSERT INTO library_series(id) VALUES('former-lantern'), ('lantern'), ('harbour');
INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at) VALUES
    ('former-lantern', 'former-lantern', 'former', '1', '1', 'origin', 0);
INSERT INTO work_alias(alias, work_id) VALUES('former-lantern', 'lantern');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES
    ('prior', 'former-lantern', 'sha-lantern', 'wp-epub-text-1'),
    ('edition', 'lantern', 'sha-lantern', 'wp-epub-text-1');
INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES
    ('prior', 'c1.xhtml', 'The lantern burned by the quay.', 'h1'),
    ('edition', 'c1.xhtml', 'The lantern burned by the quay.', 'h1'),
    ('edition', 'c2.xhtml', 'Mara walked home along the harbour wall.', 'h2');
INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES
    ('edition', 'b1', 'c1.xhtml', 0, 0, 31, 'h1'),
    ('edition', 'b2', 'c2.xhtml', 1, 0, 40, 'h2');
INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'aa', 'reader', 4000000000);
INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES
    ('ask-old', 'reader', 'harbour', 'Who keeps the light?', NULL, 1771761600),
    ('ask-new', 'reader', 'lantern', 'Where is Mara going?', NULL, 1772366400);
INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at) VALUES
    ('note', 'reader', 'reply', 'Bo answered', 'The quay is safe.', 'source:note', 'lantern', NULL, 1772625500),
    ('waits', 'reader', 'reply', 'Bo answered again', 'Mara reaches home.', 'source:waits', 'lantern', 3, 1772625400),
    ('secret', 'reader', 'reply', 'A hidden answer', 'Hidden.', 'source:secret', 'harbour', NULL, 1772625300),
    ('loan', 'reader', 'loan', 'A loan ended', 'The loan is over.', 'source:loan', 'harbour', NULL, 1772625200);
INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES
    ('reader', 'inbox.seenAt', '1772625350', 0);
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

#[derive(Debug, Clone, Copy, Default)]
struct NoLibrary;

impl Library<Sqlite> for NoLibrary {
    fn book_title(db: &Connection, book: &str) -> rusqlite::Result<String> {
        db.query_row(
            "SELECT coalesce(max(title), '') FROM catalog_book WHERE book_id=?",
            [book],
            |row| row.get(0),
        )
    }

    fn catalog_ready(_: &Connection, _: &str, _: &str) -> rusqlite::Result<bool> {
        Ok(true)
    }

    fn library_progress(
        _: &Connection,
        _: &str,
        _: &str,
        _: &str,
        _: Option<LivePlace<'_>>,
        _: Option<&View>,
    ) -> rusqlite::Result<Option<LibraryProgress>> {
        Ok(None)
    }

    fn emit_event(_: &Connection, _: Event<'_>, _: i64) -> Result<()> {
        Ok(())
    }

    fn post_to_inbox(_: &Connection, _: &Post<'_>, _: i64) -> Result<()> {
        Ok(())
    }

    fn note_chapter(_: &Connection, _: &str, _: &str) -> rusqlite::Result<Option<i32>> {
        Ok(None)
    }

    fn remember_note_place(_: &Connection, _: &str) -> Result<()> {
        Ok(())
    }

    fn note_drafts(_: &Connection, _: &str) -> rusqlite::Result<Vec<Draft>> {
        Ok(Vec::new())
    }

    fn insert_note_quietly(_: &Connection, _: &str, _: &str, _: &str, _: &notes::Input, _: i64) -> Result<Note> {
        Err(Error::Failure("no_library"))
    }

    fn validate_note(_: &notes::Input) -> Result<()> {
        Ok(())
    }

    fn shelf_books(_: &Connection, _: &str) -> rusqlite::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn change_shelf_books(_: &Connection, _: &str, _: &str, _: &BooksChange, _: i64) -> Result<Shelf> {
        Err(Error::Failure("no_library"))
    }

    fn create_shelf(_: &Connection, _: &str, _: &shelves::Input, _: i64) -> Result<Shelf> {
        Err(Error::Failure("no_library"))
    }

    fn shelf_input_valid(_: &shelves::Input) -> bool {
        true
    }

    fn shelves(_: &Connection, _: &str, _: &str, _: Option<&str>) -> rusqlite::Result<Listed> {
        Ok(Listed {
            mine: Vec::new(),
            shared: Vec::new(),
        })
    }

    fn forget_book_results(_: &Connection, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
}

reading_contract!(Sqlite, Reading<NoLibrary>, fresh());

#[test]
fn a_reader_has_stopped_once_none_of_their_books_moved_for_a_while() {
    let db = fresh();
    let read = |reader: &str, edition: &str, at: i64| {
        db.execute(
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at)
             VALUES(?1,?2,'c1.xhtml',4,1,?3)
             ON CONFLICT DO UPDATE SET saved_at=?3",
            rusqlite::params![reader, edition, at],
        )
        .unwrap()
    };
    let stopped = || Reading::<NoLibrary>::stopped(&db, 1_000, 5_000).unwrap();
    assert_eq!(stopped(), []);
    read("reader", "edition", 4_000);
    read("other", "edition", 999);
    let at_rest = Stopped {
        reader: "reader".into(),
        book: "lantern".into(),
        at: 4_000,
    };
    assert_eq!(stopped(), [at_rest]);
    read("reader", "prior", 5_001);
    assert_eq!(stopped(), [], "another book is being read");
}
