#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_store::{Sqlite, migrations};
use wordperch_telemetry::Telemetry;
use wordperch_telemetry_api::settings_contract;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
         VALUES('ann', 'c', 1, 'Ann', x'00', 1);",
    )
    .unwrap();
    db
}

settings_contract!(Sqlite, Telemetry, fresh(), "ann");
