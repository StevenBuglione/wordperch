-- What the owner lets each reader do. No row means everything the reader's Kavita account allows, as before.
-- libraries is a JSON array of Kavita library IDs, or NULL for every library the Kavita account can see.
CREATE TABLE reader_permission (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    libraries TEXT,
    download INTEGER NOT NULL DEFAULT 1 CHECK (download IN (0, 1)),
    upload INTEGER NOT NULL DEFAULT 1 CHECK (upload IN (0, 1)),
    metadata INTEGER NOT NULL DEFAULT 1 CHECK (metadata IN (0, 1)),
    intelligence INTEGER NOT NULL DEFAULT 1 CHECK (intelligence IN (0, 1)),
    updated_at INTEGER NOT NULL
);

-- An identity-provider account linked to a reader, so the reader can sign in with it. The role is the one its
-- claims mapped to at the last sign-in.
CREATE TABLE reader_oidc_identity (
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    role TEXT NOT NULL DEFAULT 'reader' CHECK (role IN ('reader', 'administrator')),
    linked_at INTEGER NOT NULL,
    signed_in_at INTEGER,
    PRIMARY KEY (issuer, subject)
);
CREATE INDEX reader_oidc_identity_by_reader ON reader_oidc_identity(principal_id);

-- A sign-in waiting for the identity provider to send the browser back. Only hashes of the state and of the
-- browser binding are kept; each row is used once and expires after a few minutes.
CREATE TABLE oidc_pending (
    state_verifier BLOB PRIMARY KEY,
    binding_verifier BLOB NOT NULL,
    code_verifier TEXT NOT NULL,
    nonce TEXT NOT NULL,
    principal_id TEXT REFERENCES library_reader(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
CREATE INDEX oidc_pending_expiry ON oidc_pending(expires_at);
