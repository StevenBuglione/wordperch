#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_intelligence::Intelligence;
use wordperch_intelligence_api::intelligence_contract;
use wordperch_store::{Sqlite, migrations};
use wordperch_voice_api::voice_choices_contract;

const SEED: &str = "
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('ann', 'source', 2, 'Ann', x'01', 1),
    ('bob', 'source', 3, 'Bob', x'01', 1);
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

intelligence_contract!(Sqlite, Intelligence, fresh());
voice_choices_contract!(Sqlite, Intelligence, fresh());
