#![expect(
    clippy::unwrap_used,
    reason = "a database or folder that cannot be made fails the test"
)]

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_library::Library;
use wordperch_library::showcase::Showcase;
use wordperch_library_api::library_contract;
use wordperch_library_api::notes::{Input, Note, Notes};
use wordperch_library_api::suggestions::{Accept, Suggestions};
use wordperch_store::{Sqlite, migrations};

const SEED: &str = "
INSERT INTO installation(singleton, id, owner) VALUES(1, 'installation', 'Owner');
INSERT INTO library_connection(id, generation, base_url) VALUES
    ('source', 1, 'https://library.invalid'),
    ('member-shelf', NULL, 'https://shelf.invalid'),
    ('member-attic', NULL, 'https://attic.invalid');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'source');
INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) VALUES
    ('member-shelf', 'shelf', 'Shelf Library', 'Calibre', 1, 1, x'00', 100),
    ('member-attic', 'attic', 'Attic Library', 'Calibre', 2, 1, x'00', 100);
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('inactive', 'source', 3, 'Cy', x'03', 0);
INSERT INTO library_series(id) VALUES('book-lantern');
INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at) VALUES
    ('book-lantern', 'book-lantern', 'source', '900', '0', 'origin', 100);
INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen) VALUES
    ('source', '900', '90', 'The Lantern', 'lantern', '2024-01-01T00:00:00', '2024-01-01', 1);
INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title,
    genres, release_year, language, word_count, pages, added_at, format) VALUES
    ('source', '900', '0', 'book-lantern', 'book-lantern', 0, 'The Lantern', 'lantern', '[\"Fantasy\"]', 1999, 'en',
        5000, 20, '2024-01-01T00:00:00', 'epub');
INSERT INTO catalog_writer(connection_id, upstream_series, upstream_chapter, person_id, name, position) VALUES
    ('source', '900', '0', '7', 'Mara Quill', 0);
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('edition', 'book-lantern', 'sha', 'v1');
INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES
    ('edition', 'c1.xhtml', 'The lantern burned low over the quiet harbour.', 'sha');
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    wordperch_store::filing::register(&db).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn noted(db: &Connection, author: Option<&str>, body: &str, now: i64) -> Note {
    let input = Input {
        href: "c1.xhtml".into(),
        start: 4,
        end: 11,
        quote: "lantern".into(),
        body: body.into(),
        chapter: Some(1),
        id: None,
        author: author.map(str::to_owned),
    };
    <Library as Notes<Sqlite>>::insert(db, "reader", "book-lantern", "edition", &input, now).unwrap()
}

#[test]
fn merged_notes_keep_their_authors_and_get_them_back_when_undone() {
    let db = fresh();
    let agents = noted(&db, Some("Desk helper"), "Why does it stay lit?", 100);
    let own = noted(&db, None, "Ask about the oil.", 200);
    let everyone: Option<&std::collections::HashSet<String>> = None;
    let offered = <Library as Suggestions<Sqlite>>::list(&db, "reader", everyone, 300, Language::English).unwrap();
    let merge = offered.iter().find(|s| s.kind == "merge").unwrap();
    let accept = Accept {
        operation: "00000000-0000-4000-8000-0000000000b1".into(),
        ids: vec![merge.id.clone()],
    };
    let done = <Library as Suggestions<Sqlite>>::accept(&db, "reader", &accept, 400).unwrap();
    let kept = done.changed.first().unwrap();
    let written = |id: &str| if id == agents.id { &agents.author } else { &own.author };
    assert_eq!(&kept.author, written(&kept.id));
    let undone = <Library as Notes<Sqlite>>::restore(&db, "reader", &kept.id, 1, kept.revision, 500).unwrap();
    assert_eq!(&undone.author, written(&undone.id));
    let back = <Library as Notes<Sqlite>>::for_book(&db, "reader", "book-lantern").unwrap();
    assert_eq!(back.len(), 2);
    for note in &back {
        assert_eq!(&note.author, written(&note.id));
    }
}

#[test]
fn a_note_saved_again_is_the_one_already_kept() {
    let db = fresh();
    let mut input = Input {
        href: "c1.xhtml".into(),
        start: 4,
        end: 11,
        quote: "lantern".into(),
        body: "The keeper signed both.".into(),
        chapter: Some(1),
        id: Some("00000000-0000-5000-8000-0000000000a1".into()),
        author: None,
    };
    let save = |input: &Input, now| {
        <Library as Notes<Sqlite>>::insert(&db, "reader", "book-lantern", "edition", input, now).unwrap()
    };
    let first = save(&input, 100);
    <Library as Notes<Sqlite>>::change(&db, "reader", &first.id, "My own words", 200, None).unwrap();
    input.body = "The keeper signed one.".into();
    let again = save(&input, 300);
    assert_eq!(
        (again.id, again.body.as_str(), again.revision),
        (first.id, "My own words", 2)
    );
    let kept = <Library as Notes<Sqlite>>::for_book(&db, "reader", "book-lantern").unwrap();
    assert_eq!(kept.len(), 1);
}

library_contract!(Sqlite, Library, Showcase, fresh(), folder());
