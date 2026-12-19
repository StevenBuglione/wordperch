#![expect(
    clippy::unwrap_used,
    reason = "a database or folder that cannot be made fails the test"
)]

use rusqlite::Connection;
use wordperch_library::Library;
use wordperch_library::showcase::Showcase;
use wordperch_library_api::library_contract;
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
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

library_contract!(Sqlite, Library, Showcase, fresh(), folder());
