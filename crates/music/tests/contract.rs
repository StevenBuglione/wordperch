#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::{Connection, Transaction};
use wordperch_music::Music;
use wordperch_music_api::music_access_contract;
use wordperch_store::{Sqlite, migrations};

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "INSERT INTO library_reader(id, name, key_ciphertext, active, key_in_vault)
         VALUES('ann', 'Ann', x'01', 1, 1), ('bob', 'Bob', x'01', 1, 1)",
    )
    .unwrap();
    db
}

fn begin(db: &mut Connection) -> Transaction<'_> {
    db.transaction().unwrap()
}

music_access_contract!(Sqlite, Music, fresh(), begin);
