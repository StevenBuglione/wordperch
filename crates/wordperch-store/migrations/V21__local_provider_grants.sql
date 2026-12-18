CREATE TABLE local_provider_grant (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    profile TEXT NOT NULL,
    granted_at INTEGER NOT NULL,
    PRIMARY KEY(principal_id,profile)
);
