-- The owner sets up the identity provider in Admin (#138). Its plain settings live in server_setting; the client
-- secret is sealed with the installation key here, so a database backup holds no secret in plaintext.
CREATE TABLE server_secret (
    name TEXT PRIMARY KEY,
    ciphertext BLOB NOT NULL,
    updated_at INTEGER NOT NULL
);

-- The email the owner expects a reader to sign in with. A provider account whose verified email matches is linked
-- to that reader at its first sign-in.
CREATE TABLE reader_sign_in_email (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    email TEXT NOT NULL UNIQUE,
    set_at INTEGER NOT NULL
);

-- Permissions for members of a provider group. A reader in several groups gets everything any of them allows.
-- libraries is a JSON array of Kavita library IDs, or NULL for every library.
CREATE TABLE oidc_group_permission (
    group_name TEXT PRIMARY KEY,
    libraries TEXT,
    download INTEGER NOT NULL CHECK (download IN (0, 1)),
    upload INTEGER NOT NULL CHECK (upload IN (0, 1)),
    metadata INTEGER NOT NULL CHECK (metadata IN (0, 1)),
    intelligence INTEGER NOT NULL CHECK (intelligence IN (0, 1)),
    updated_at INTEGER NOT NULL
);

-- Who set a reader's permissions: the owner, by hand, or the provider's groups at the reader's last sign-in. The
-- owner's choice always wins; rows from before this were all set by the owner.
ALTER TABLE reader_permission ADD COLUMN set_by TEXT NOT NULL DEFAULT 'owner' CHECK (set_by IN ('owner', 'groups'));

-- The groups the provider named at the account's last sign-in, as a JSON array, so the owner sees why.
ALTER TABLE reader_oidc_identity ADD COLUMN groups TEXT;
