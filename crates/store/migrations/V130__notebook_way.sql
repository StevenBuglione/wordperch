-- How a reader likes their notes kept (#332): one layout for every page, and rules in their own words. Without a row or
-- a rule, notes are kept as they always were. Times are in milliseconds. A page's own layout wins over the one here
-- unless it is plain, so changing this one touches no page.
CREATE TABLE notebook_way (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    layout TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

-- book_id is NULL for a rule about every book. sort goes up each time a rule is added or changed: the higher one wins
-- when two can't both be followed.
CREATE TABLE notebook_rule (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT,
    words TEXT NOT NULL,
    author TEXT NOT NULL CHECK (author IN ('reader','agent')),
    sort INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX notebook_rule_reader ON notebook_rule(principal_id, sort);

-- Two rules that can't both be followed. The older one is set aside, in the newer one's book when that has one. Removing
-- or changing either rule takes the row away, and the older rule counts again.
CREATE TABLE notebook_rule_clash (
    older_id TEXT NOT NULL REFERENCES notebook_rule(id) ON DELETE CASCADE,
    newer_id TEXT NOT NULL REFERENCES notebook_rule(id) ON DELETE CASCADE,
    PRIMARY KEY (older_id, newer_id)
) WITHOUT ROWID;
CREATE INDEX notebook_rule_clash_newer ON notebook_rule_clash(newer_id);

-- What one page would look like with a rule or a layout, kept until the reader says yes or no. Nothing on the page has
-- changed yet. lines is JSON: what each of its lines would become, and NULL while a model still works it out, so that a
-- failed one can be asked for again. It is worth nothing once the page's revision moves on.
-- turn is the answer an agent made it in, which can't also be the one that keeps it.
CREATE TABLE notebook_trial (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    page_id TEXT NOT NULL REFERENCES notebook_page(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    book_id TEXT NOT NULL,
    rule_id TEXT REFERENCES notebook_rule(id) ON DELETE CASCADE,
    layout TEXT,
    lines TEXT,
    place TEXT NOT NULL,
    turn TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX notebook_trial_page ON notebook_trial(page_id);
CREATE INDEX notebook_trial_rule ON notebook_trial(rule_id) WHERE rule_id IS NOT NULL;
