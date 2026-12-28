#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_audiobooks::Audiobooks;
use wordperch_audiobooks_api::audiobooks_contract;
use wordperch_store::{Sqlite, migrations};

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    wordperch_store::filing::register(&db).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

audiobooks_contract!(Sqlite, Audiobooks, fresh());
