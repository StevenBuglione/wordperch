CREATE TABLE study_prompt_job (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    owner_session BLOB NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    profile TEXT NOT NULL,
    operation TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('queued','running','succeeded','failed','cancelled')),
    result TEXT,
    reason TEXT,
    expires_at INTEGER NOT NULL,
    lease_until INTEGER,
    fence TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE(principal_id,operation),
    FOREIGN KEY(edition_id,href) REFERENCES reading_resource(edition_id,href)
);
CREATE INDEX study_prompt_job_queue ON study_prompt_job(state,created_at);
CREATE INDEX study_prompt_job_expiry ON study_prompt_job(expires_at);
