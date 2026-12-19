#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_reading::Reading;
use wordperch_reading_api::reading_contract;
use wordperch_store::{Sqlite, migrations};

const SEED: &str = "
INSERT OR IGNORE INTO installation(singleton, id) VALUES(1, 'installation');
INSERT INTO library_connection(id, generation, base_url) VALUES
    ('former', 1, 'https://former.invalid'),
    ('source', 2, 'https://library.invalid');
INSERT INTO library_active_source(singleton, connection_id) VALUES(1, 'source');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1),
    ('previous', 'former', 3, 'Cy', x'03', 1);
INSERT INTO library_series(id) VALUES('former-lantern'), ('lantern'), ('harbour');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES
    ('prior', 'former-lantern', 'sha-lantern', 'wp-epub-text-1'),
    ('edition', 'lantern', 'sha-lantern', 'wp-epub-text-1');
INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES
    ('prior', 'c1.xhtml', 'The lantern burned by the quay.', 'h1'),
    ('edition', 'c1.xhtml', 'The lantern burned by the quay.', 'h1'),
    ('edition', 'c2.xhtml', 'Mara walked home along the harbour wall.', 'h2');
INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES
    ('edition', 'b1', 'c1.xhtml', 0, 0, 31, 'h1'),
    ('edition', 'b2', 'c2.xhtml', 1, 0, 40, 'h2');
INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'aa', 'reader', 4000000000);
INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES
    ('ask-old', 'reader', 'harbour', 'Who keeps the light?', NULL, 1771761600),
    ('ask-new', 'reader', 'lantern', 'Where is Mara going?', NULL, 1772366400);
INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at) VALUES
    ('note', 'reader', 'reply', 'Bo answered', 'The quay is safe.', 'source:note', 'lantern', NULL, 1772625500),
    ('waits', 'reader', 'reply', 'Bo answered again', 'Mara reaches home.', 'source:waits', 'lantern', 3, 1772625400),
    ('secret', 'reader', 'reply', 'A hidden answer', 'Hidden.', 'source:secret', 'harbour', NULL, 1772625300),
    ('loan', 'reader', 'loan', 'A loan ended', 'The loan is over.', 'source:loan', 'harbour', NULL, 1772625200);
INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES
    ('reader', 'inbox.seenAt', '1772625350', 0);
";

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

reading_contract!(Sqlite, Reading, fresh());
