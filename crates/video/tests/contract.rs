#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::{Connection, Transaction};
use wordperch_store::{Sqlite, migrations};
use wordperch_video::Video;
use wordperch_video_api::video_contract;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db.execute_batch(
        "INSERT INTO library_reader(id, name, key_ciphertext, active, key_in_vault)
             VALUES('ann', 'Ann', x'01', 1, 1), ('bob', 'Bob', x'01', 1, 1);
         INSERT INTO library_connection(id, base_url) VALUES('home', 'https://library.invalid');
         INSERT INTO library_series(id) VALUES('book-1'), ('book-2');
         INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
             VALUES('book-1', 'book-1', 'home', '9', '1', 'origin', 1), ('book-2', 'book-2', 'home', '9', '2', 'origin', 1);
         INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at,
                 book_count, seen)
             VALUES('home', '9', '3', 'Tide', 'tide', '2026-01-01', '2026-01-01', 2, 1);
         INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title,
                 sort_title, added_at)
             VALUES('home', '9', '1', 'book-1', 'book-1', 1, 'One', 'one', '2026-01-01'),
                 ('home', '9', '2', 'book-2', 'book-2', 2, 'Two', 'two', '2026-01-01');",
    )
    .unwrap();
    db
}

fn begin(db: &mut Connection) -> Transaction<'_> {
    db.transaction().unwrap()
}

video_contract!(Sqlite, Video, fresh(), begin);
