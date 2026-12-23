-- The one reading account that may open administration, linked by the owner while signed in as the owner.
CREATE TABLE admin_account (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    linked_at INTEGER NOT NULL
);

-- The sign-ins of that account trusted to open administration. Trust belongs to one sign-in and ends with it, so
-- signing out, resetting the password and signing out everywhere all revoke it. The secret is what the phone releases
-- after Face ID or a fingerprint, and only its verifier is kept.
CREATE TABLE admin_trusted_device (
    verifier BLOB PRIMARY KEY NOT NULL REFERENCES session_device(verifier) ON DELETE CASCADE,
    secret_verifier BLOB,
    trusted_at INTEGER NOT NULL,
    failures INTEGER NOT NULL DEFAULT 0,
    locked_until INTEGER NOT NULL DEFAULT 0
);

-- One request per sign-in to become trusted. Until it is approved it grants nothing.
CREATE TABLE admin_approval (
    id TEXT PRIMARY KEY NOT NULL,
    verifier BLOB NOT NULL UNIQUE REFERENCES session_device(verifier) ON DELETE CASCADE,
    state TEXT NOT NULL CHECK (state IN ('waiting', 'approved', 'refused')),
    requested_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

-- The owner sessions a trusted device opened. One made from a terminal code or an identity provider isn't here.
CREATE TABLE admin_session_device (
    verifier BLOB PRIMARY KEY NOT NULL REFERENCES admin_session(verifier) ON DELETE CASCADE,
    device BLOB NOT NULL REFERENCES admin_trusted_device(verifier) ON DELETE CASCADE
);
CREATE INDEX admin_session_by_device ON admin_session_device(device);

CREATE TRIGGER admin_session_ends_with_its_device AFTER DELETE ON admin_session_device BEGIN
    DELETE FROM admin_session WHERE verifier = OLD.verifier;
END;

-- A device that loses its trust leaves nothing behind that it may have approved.
CREATE TRIGGER admin_approvals_end_with_trust AFTER DELETE ON admin_trusted_device BEGIN
    DELETE FROM admin_approval;
END;

CREATE TRIGGER admin_trust_ends_with_the_link AFTER DELETE ON admin_account BEGIN
    DELETE FROM admin_trusted_device;
    DELETE FROM admin_approval;
END;
