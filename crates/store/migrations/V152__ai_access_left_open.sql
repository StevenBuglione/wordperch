-- An AI account a reader disconnected without a confirmation that the access ended (#195). held is 1 when the program
-- could not sign out, so the sign-in may still be on this server, and 0 when only the provider's answer is missing. The
-- name and page are kept here because the provider may be removed later. The row stays until the reader settles it.
CREATE TABLE reader_ai_unresolved (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (length(provider) BETWEEN 1 AND 64),
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
    page TEXT CHECK (page IS NULL OR length(page) BETWEEN 1 AND 2048),
    held INTEGER NOT NULL CHECK (held IN (0, 1)),
    since INTEGER NOT NULL,
    PRIMARY KEY (principal_id, provider)
);
