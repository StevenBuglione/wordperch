#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_mcp::Mcp;
use wordperch_mcp_api::mcp_contract;
use wordperch_store::{Sqlite, migrations};

const SEED: &str = r"
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('inactive', 'source', 3, 'Cy', x'03', 0);
INSERT INTO api_key(id, principal_id, kind, label, hint, verifier, allow_changes, created_at, last_used_at,
    revoked_at) VALUES
    ('key-reader', 'reader', 'agent', 'Lab agent', '0000',
        x'fa18a0a5c06fa0a64d82a479edd5ca9beaa055c0d168bd0447671e81a687e795', 1, 100, 1772365800, NULL),
    ('key-other', 'other', 'agent', 'Other agent', '0000',
        x'a2c169f055d82f2a3613ecfd86438b394ffd50c8bae91dc8d87415e9369c0cb3', 0, 100, 1772366390, NULL),
    ('key-revoked', 'reader', 'agent', 'Revoked agent', '0000',
        x'd99659497db7cc252d0ac9c41b6dbef5cb89e4d2e3b6c61fe08541dd7149c5cc', 0, 100, NULL, 200),
    ('key-inactive', 'inactive', 'agent', 'Inactive agent', '0000',
        x'047ffb0f5a2caba2ddd03b507c9d41918eb69afd105212a5ebc48a59b10c42c9', 0, 100, NULL, NULL),
    ('key-script', 'reader', 'script', 'Script', '0000',
        x'0030806d54ac9230f643c3edd6bf571417b2905be00b49ea18cd1d2e9707a00f', 0, 100, NULL, NULL),
    ('key-unused', 'reader', 'agent', 'Unused agent', '0000',
        x'd977d5d93b48bcc33bf59f393e2fe3cf2f91e99f19a8aa626b9517d3f2a460dc', 0, 100, NULL, NULL);
INSERT INTO agent_activity(principal_id, token_id, tool, book_id, summary, chars, at) VALUES
    ('reader', 'key-reader', 'get_passage', 'book-lantern', 'Quoted the opening', 300, 100),
    ('reader', 'key-reader', 'get_passage', 'book-lantern', 'Quoted the harbour scene', 500, 200),
    ('reader', 'key-reader', 'get_passage', 'book-harbour', 'Quoted the map', 50, 300),
    ('other', 'key-other', 'get_passage', 'book-lantern', 'Quoted the opening', 70, 100);
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

fn used(db: &Connection, id: &str) -> Option<i64> {
    db.query_row("SELECT last_used_at FROM api_key WHERE id=?", [id], |row| row.get(0))
        .unwrap()
}

mcp_contract!(Sqlite, Mcp, fresh(), used);
