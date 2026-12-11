-- Devices that asked to be told about Inbox news while WordPerch is closed (F-20).
-- A device holds its own keys; the server keeps only what it needs to encrypt to it.
CREATE TABLE push_device (
    principal_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    -- The sign-in this device registered with: when it ends (sign-out, a month unused), so do its alerts.
    session_verifier BLOB NOT NULL,
    device_name TEXT NOT NULL,
    transport TEXT NOT NULL CHECK (transport IN ('webpush', 'unifiedpush', 'relay')),
    endpoint TEXT NOT NULL,
    p256dh TEXT,
    auth TEXT,
    kinds TEXT NOT NULL DEFAULT '',
    quiet TEXT NOT NULL DEFAULT 'off',
    utc_offset_minutes INTEGER NOT NULL DEFAULT 0,
    pushed_through INTEGER NOT NULL,
    failures INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    last_sent_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, device_id)
);
CREATE INDEX push_device_updated ON push_device(updated_at);
