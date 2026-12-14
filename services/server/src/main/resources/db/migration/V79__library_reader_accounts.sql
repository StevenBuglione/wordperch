-- Readers' own accounts on another library (#186). See docs/v2.0/platform/library-identity.md.
-- The owner turns this on for a library that has accounts of its own. Each reader then links their account from
-- Settings: its key goes into their vault slot library/<connection>, and this table records which account it is.
-- Unlinking deletes the row and the slot only; the reader's places and notes are keyed on works and stay. Removing the
-- library keeps both, so adding it back finds every reader still linked.
ALTER TABLE library_member ADD COLUMN reader_accounts INTEGER NOT NULL DEFAULT 0 CHECK (reader_accounts IN (0, 1));

CREATE TABLE library_member_account (
    reader_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id TEXT NOT NULL CHECK (length(upstream_id) BETWEEN 1 AND 128),
    account_name TEXT NOT NULL CHECK (length(account_name) BETWEEN 1 AND 200),
    linked_at INTEGER NOT NULL,
    PRIMARY KEY (reader_id, connection_id)
);
