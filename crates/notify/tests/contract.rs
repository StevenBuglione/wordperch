#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_notify::Notify;
use wordperch_notify_api::notify_contract;
use wordperch_store::{Sqlite, migrations};

const SEED: &str = r#"
INSERT INTO installation(singleton, id, owner) VALUES(1, 'installation', 'Owner');
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'source');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('keeper', 'source', 3, 'Cy', x'03', 1);
INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'0A0A', 'reader', 4102444800);
INSERT INTO library_series(id) VALUES('book-lantern');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('edition', 'book-lantern', 'sha', 'v1');
INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at) VALUES
    ('reader', 'edition', 'c1.xhtml', 40, 1, 1772366300);
INSERT INTO plugin_registry_install(plugin_id, registry_id, registry_url, version, sha256, key_id, publisher,
    permissions_json, approved_at) VALUES
    ('registry-lab', 'registry', 'https://registry.invalid/', '1.0.0', 'sha', 'key', 'Lab', '[]', 100);
INSERT INTO plugin_reader_choice(principal_id, plugin_id, turned_on_at) VALUES('reader', 'registry-lab', 100);
INSERT INTO automation(id, principal_id, target, label, events, config, paused, created_at, updated_at) VALUES
    ('feed', 'keeper', 'webhook', 'Feed', '["book.finished","highlight.created"]',
        '{"url":"https://hooks.example.test/feed"}', 0, 100, 100),
    ('quiet', 'keeper', 'markdown', 'Quiet', '["book.finished"]', '{"folder":"Notes"}', 1, 101, 101);
INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at) VALUES
    ('event-finished', 'keeper', 'book.finished', 'book-lantern', 'book-lantern', '{"bookId":"book-lantern"}', 500),
    ('event-highlight', 'keeper', 'highlight.created', 'highlight-1', 'book-lantern', '{"highlightId":"highlight-1"}', 600);
INSERT INTO automation_delivery(seq, automation_id, event_id, state, attempts, next_at) VALUES
    (1, 'feed', 'event-finished', 'pending', 0, 500),
    (2, 'feed', 'event-highlight', 'pending', 0, 600),
    (3, 'quiet', 'event-finished', 'pending', 0, 500);
"#;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

notify_contract!(Sqlite, Notify, fresh());
