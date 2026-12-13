-- No command, audio, quote or credential. Session and bookmark deletion invalidate the receipt.
CREATE TABLE voice_bookmark_turn (
    id TEXT PRIMARY KEY,
    owner_session BLOB NOT NULL REFERENCES reader_session(verifier) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    policy_revision INTEGER NOT NULL,
    boot TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    bookmark_id TEXT UNIQUE REFERENCES reader_bookmark(id) ON DELETE CASCADE,
    CHECK(bookmark_id IS NULL OR bookmark_id=id)
);
CREATE INDEX voice_turn_expiry ON voice_bookmark_turn(expires_at);
CREATE INDEX voice_turn_session ON voice_bookmark_turn(owner_session);
