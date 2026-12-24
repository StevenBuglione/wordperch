#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_sources::Sources;
use wordperch_sources_api::sources_contract;
use wordperch_store::{Sqlite, migrations};

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

sources_contract!(Sqlite, Sources, fresh());
