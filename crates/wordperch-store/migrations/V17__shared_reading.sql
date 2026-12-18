CREATE TABLE shared_reading (
    display_id TEXT PRIMARY KEY REFERENCES display_device(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL,
    owner_session BLOB NOT NULL REFERENCES reader_session(verifier) ON DELETE CASCADE,
    title TEXT NOT NULL,
    href TEXT NOT NULL,
    offset INTEGER NOT NULL,
    wpm INTEGER NOT NULL CHECK(wpm BETWEEN 60 AND 2400),
    playing INTEGER NOT NULL CHECK(playing IN (0,1)),
    started_ms INTEGER NOT NULL,
    writer TEXT NOT NULL CHECK(writer IN ('web','tv')),
    epoch TEXT NOT NULL,
    revision INTEGER NOT NULL,
    lease_ms INTEGER NOT NULL,
    boot TEXT NOT NULL,
    pending TEXT CHECK(pending IN ('web','tv')),
    pending_ms INTEGER,
    checkpoint_revision INTEGER NOT NULL,
    resume_offset INTEGER NOT NULL,
    session_id TEXT NOT NULL,
    FOREIGN KEY(edition_id,href) REFERENCES reading_resource(edition_id,href)
);
CREATE UNIQUE INDEX shared_reading_attachment ON shared_reading(owner_session);

CREATE TABLE shared_reading_receipt (
    display_id TEXT NOT NULL REFERENCES shared_reading(display_id) ON DELETE CASCADE,
    operation TEXT NOT NULL,
    actor TEXT NOT NULL,
    request TEXT NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY(display_id,operation)
);
