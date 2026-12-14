-- Passwords a reader makes for other reading apps over OPDS (#129). Only a SHA-256 digest of each password is kept;
-- the login is a generated name, never the reader's own. Revoked passwords stay listed with their downloads.
CREATE TABLE reading_app_password (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    label TEXT NOT NULL,
    login TEXT NOT NULL UNIQUE,
    verifier BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    last_used_at INTEGER,
    revoked_at INTEGER
);
CREATE INDEX reading_app_password_reader ON reading_app_password(principal_id);

-- Each book a reading app downloaded, for the reader's own log beside the password.
CREATE TABLE reading_app_download (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    password_id TEXT NOT NULL REFERENCES reading_app_password(id),
    book_id TEXT NOT NULL,
    title TEXT NOT NULL,
    downloaded_at INTEGER NOT NULL
);
CREATE INDEX reading_app_download_password ON reading_app_download(password_id, downloaded_at);
