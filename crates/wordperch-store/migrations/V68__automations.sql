-- Readers' automations (#108): what each reader chose to send where, the events that happened while one was on, and
-- each automation's delivery of each event. Delivery is at least once and in order per automation; see
-- docs/v2.0/platform/automations.md.

-- target is markdown, webhook, readwise or hook. config holds what the target needs that is not a secret: a webhook's
-- address, a Markdown folder's name, a plugin hook's plugin and hook ids. secret is a webhook's signing secret or a
-- Readwise token, sealed with the installation key for this reader and automation; it is never shown again.
CREATE TABLE automation (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    target TEXT NOT NULL CHECK(target IN ('markdown', 'webhook', 'readwise', 'hook')),
    label TEXT NOT NULL,
    events TEXT NOT NULL,
    config TEXT NOT NULL,
    paused INTEGER NOT NULL DEFAULT 0 CHECK(paused IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_state TEXT,
    last_at INTEGER,
    last_detail TEXT,
    secret BLOB
);
CREATE INDEX automation_reader ON automation(principal_id);

-- An event is kept only while some automation of its reader still has to deliver it. subject makes an event happen
-- once: the same chapter completed twice, or the same note saved again, is one event. data holds ids and numbers only;
-- text is read when the event is delivered, so an edited, deleted or newly private note sends what is true then.
CREATE TABLE automation_event (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    kind TEXT NOT NULL,
    subject TEXT NOT NULL,
    book_id TEXT NOT NULL,
    data TEXT NOT NULL,
    at INTEGER NOT NULL,
    UNIQUE(principal_id, kind, subject)
);

-- seq orders an automation's deliveries. state is pending, delivered, skipped (nothing to send any more) or failed
-- (refused for good, or out of retries).
CREATE TABLE automation_delivery (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    automation_id TEXT NOT NULL REFERENCES automation(id),
    event_id TEXT NOT NULL REFERENCES automation_event(id),
    state TEXT NOT NULL CHECK(state IN ('pending', 'delivered', 'skipped', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    next_at INTEGER NOT NULL,
    detail TEXT,
    finished_at INTEGER,
    UNIQUE(automation_id, event_id)
);
CREATE INDEX automation_delivery_due ON automation_delivery(state, next_at);
CREATE INDEX automation_delivery_history ON automation_delivery(automation_id, seq);
