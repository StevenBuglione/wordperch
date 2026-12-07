ALTER TABLE display_reader_session ADD COLUMN epoch TEXT;
ALTER TABLE display_reader_session ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
ALTER TABLE display_reader_session ADD COLUMN lease_until INTEGER NOT NULL DEFAULT 0;

CREATE TABLE display_command_receipt (
    device_id TEXT NOT NULL REFERENCES display_reader_session(device_id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    epoch TEXT NOT NULL,
    expected_revision INTEGER NOT NULL,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL,
    PRIMARY KEY(device_id,operation_id)
);
