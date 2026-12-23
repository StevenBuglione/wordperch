-- What each reading sign-in is running on, so a reader can recognise it and sign it out. A sign-in made before this
-- keeps working and has no name until its device is next used. No address or location is ever kept.
CREATE TABLE session_device (
    verifier BLOB PRIMARY KEY NOT NULL REFERENCES reader_session(verifier) ON DELETE CASCADE,
    id TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL DEFAULT 'unknown' CHECK (kind IN ('unknown', 'phone', 'tablet', 'browser', 'tv')),
    reported_name TEXT,
    chosen_name TEXT,
    signed_in_at INTEGER,
    last_active_at INTEGER
);
INSERT INTO session_device(verifier, id)
    SELECT verifier, lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' ||
        substr(lower(hex(randomblob(2))), 2) || '-a' || substr(lower(hex(randomblob(2))), 2) || '-' ||
        lower(hex(randomblob(6)))
    FROM reader_session;

-- Every sign-in has a device from the moment it exists, whichever way it was made.
CREATE TRIGGER reader_session_device AFTER INSERT ON reader_session BEGIN
    INSERT INTO session_device(verifier, id) VALUES (NEW.verifier,
        lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' ||
        substr(lower(hex(randomblob(2))), 2) || '-a' || substr(lower(hex(randomblob(2))), 2) || '-' ||
        lower(hex(randomblob(6))));
END;

-- A sign-in's notifications end with it, not at the next delivery round.
CREATE TRIGGER reader_session_alerts AFTER DELETE ON reader_session BEGIN
    DELETE FROM push_device WHERE session_verifier = OLD.verifier;
END;

ALTER TABLE display_device ADD COLUMN last_active_at INTEGER;

-- Sign-ins someone ended from elsewhere. The device asks when it next connects, and then deletes its saved books.
CREATE TABLE signed_out_session (
    verifier BLOB PRIMARY KEY NOT NULL,
    ended_at INTEGER NOT NULL
);
