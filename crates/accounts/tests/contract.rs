#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::{Connection, Transaction};
use wordperch_accounts::Accounts;
use wordperch_accounts_api::accounts_contract;
use wordperch_accounts_api::contract::CODE;
use wordperch_crypto::tokens::verifier;
use wordperch_store::{Sqlite, migrations};

const SEED: &str = "
INSERT INTO installation(singleton, id, owner) VALUES(1, 'installation', 'Owner');
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'source');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('unfinished', 'source', 3, 'Cy', x'03', 0);
INSERT INTO reader_account(principal_id, username, password_hash, recovery_verifier, changed_at, legacy_sign_in) VALUES
    ('reader', 'ada', 'unused', randomblob(32), 1, 1),
    ('other', 'bo', 'unused', randomblob(32), 1, 1);
INSERT INTO server_setting(name, value) VALUES('catalog_total', '12');
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db.execute(
        "INSERT INTO bootstrap_challenge VALUES(1, ?, 2000000, 0, 1)",
        [verifier(CODE).as_slice()],
    )
    .unwrap();
    db
}

fn begin(db: &mut Connection) -> Transaction<'_> {
    db.transaction().unwrap()
}

accounts_contract!(Sqlite, Accounts, fresh(), begin);
