-- Keep the owner grant authoritative. A fresh nonce invalidates queued requests
-- and cached results even if a profile is re-granted in the same second.
ALTER TABLE local_provider_grant ADD COLUMN generation TEXT NOT NULL DEFAULT '';
UPDATE local_provider_grant SET generation=lower(hex(randomblob(16)));
CREATE TRIGGER local_grant_generation AFTER INSERT ON local_provider_grant
BEGIN
  UPDATE local_provider_grant SET generation=lower(hex(randomblob(16)))
    WHERE principal_id=NEW.principal_id AND profile=NEW.profile;
END;

CREATE TABLE ai_preference (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    settings TEXT NOT NULL
);
CREATE TABLE ai_book_policy (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    private INTEGER NOT NULL CHECK(private IN (0,1)),
    revision INTEGER NOT NULL,
    PRIMARY KEY(principal_id,book_id)
);
-- Receipts contain no questions, excerpts or generated content.
CREATE TABLE ai_operation (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    task TEXT NOT NULL,
    model TEXT NOT NULL,
    destination TEXT NOT NULL,
    state TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    PRIMARY KEY(principal_id,id)
);
CREATE INDEX ai_operation_history ON ai_operation(principal_id,started_at DESC);
