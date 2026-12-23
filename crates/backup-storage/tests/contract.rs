#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_backup_storage::BackupStorage;
use wordperch_backup_storage_api::backup_storage_contract;
use wordperch_store::{Sqlite, migrations};

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

backup_storage_contract!(Sqlite, BackupStorage, fresh());
