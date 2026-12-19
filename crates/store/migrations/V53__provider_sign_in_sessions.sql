-- Every sign-in through the owner's identity provider, with what it issued, so the provider can end it: a
-- back-channel logout names the account or its provider session, and a periodic refresh notices a removed account or
-- role. A sign-in the provider has not confirmed for a while ends on its own.
CREATE TABLE oidc_sign_in (
    id TEXT PRIMARY KEY,
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    -- The provider's session ID ("sid"), when its ID token carries one.
    sid TEXT,
    principal_id TEXT REFERENCES library_reader(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('reader', 'administrator')),
    reader_session BLOB,
    reader_expires_at INTEGER,
    owner_session BLOB,
    owner_expires_at INTEGER,
    -- The provider's refresh token, sealed with the installation key; null when the provider issued none.
    refresh_ciphertext BLOB,
    signed_in_at INTEGER NOT NULL,
    checked_at INTEGER NOT NULL
);
CREATE INDEX oidc_sign_in_by_account ON oidc_sign_in(issuer, subject);
CREATE INDEX oidc_sign_in_by_sid ON oidc_sign_in(issuer, sid);
CREATE INDEX oidc_sign_in_by_check ON oidc_sign_in(checked_at);
CREATE UNIQUE INDEX oidc_sign_in_by_reader_session ON oidc_sign_in(reader_session);

-- A TV paired from a provider sign-in ends with it. The pairing ID becomes the TV's device ID.
CREATE TABLE oidc_sign_in_display (
    device_id TEXT PRIMARY KEY,
    sign_in TEXT NOT NULL REFERENCES oidc_sign_in(id) ON DELETE CASCADE,
    -- The TV's own expiry, read once it has paired.
    expires_at INTEGER
);
CREATE INDEX oidc_sign_in_display_by_sign_in ON oidc_sign_in_display(sign_in);

-- Logout tokens already acted on, so a replayed one can't sign someone out again after they sign back in.
CREATE TABLE oidc_logout_token (
    issuer TEXT NOT NULL,
    jti TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (issuer, jti)
);
