-- What an admin said about authors and series that are in the library twice (#374). A library's own names are never
-- changed: the books are only shown under the other name. One row here is one decision, and removing it undoes it.
CREATE TABLE tidy_step (
    id TEXT PRIMARY KEY NOT NULL,
    about TEXT NOT NULL CHECK (about IN ('author', 'series')),
    outcome TEXT NOT NULL CHECK (outcome IN ('joined', 'apart')),
    -- The name that stayed, and every name it was about, as a JSON array.
    name TEXT NOT NULL,
    names TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- What is shown as something else. `to_…` is what the admin chose. `shown_…` is where that ends after later joins.
CREATE TABLE tidy_joined (
    about TEXT NOT NULL CHECK (about IN ('author', 'series')),
    connection_id TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    upstream_id TEXT NOT NULL,
    to_connection TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    to_id TEXT NOT NULL,
    shown_connection TEXT NOT NULL,
    shown_id TEXT NOT NULL,
    step TEXT NOT NULL REFERENCES tidy_step(id) ON DELETE CASCADE,
    PRIMARY KEY (about, connection_id, upstream_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX tidy_joined_step ON tidy_joined(step);
CREATE INDEX tidy_joined_to ON tidy_joined(to_connection);

-- Two that are not the same, whatever their names say. They are never suggested again.
CREATE TABLE tidy_apart (
    about TEXT NOT NULL CHECK (about IN ('author', 'series')),
    one_connection TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    one_id TEXT NOT NULL,
    other_connection TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    other_id TEXT NOT NULL,
    step TEXT NOT NULL REFERENCES tidy_step(id) ON DELETE CASCADE,
    PRIMARY KEY (about, one_connection, one_id, other_connection, other_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX tidy_apart_step ON tidy_apart(step);
CREATE INDEX tidy_apart_other ON tidy_apart(other_connection);

-- The series a copy is shown in when that isn't its own: where it was placed when it was added, or where an admin
-- joined its series.
CREATE VIEW shown_series AS
    SELECT p.copy_id, COALESCE(j.shown_connection, p.connection_id) AS connection_id,
        COALESCE(j.shown_id, p.upstream_series) AS upstream_series
    FROM copy_series p LEFT JOIN tidy_joined j
        ON j.about = 'series' AND j.connection_id = p.connection_id AND j.upstream_id = p.upstream_series
    UNION ALL
    SELECT c.id, j.shown_connection, j.shown_id
    FROM tidy_joined j CROSS JOIN library_copy c ON c.connection_id = j.connection_id AND c.upstream_series = j.upstream_id
    WHERE j.about = 'series' AND NOT EXISTS (SELECT 1 FROM copy_series p WHERE p.copy_id = c.id);

-- The author a copy's own author is shown under, in the same way.
CREATE VIEW shown_writer AS
    SELECT k.copy_id, k.person_id, COALESCE(j.shown_connection, k.connection_id) AS connection_id,
        COALESCE(j.shown_id, k.author_id) AS author_id
    FROM copy_writer k LEFT JOIN tidy_joined j
        ON j.about = 'author' AND j.connection_id = k.connection_id AND j.upstream_id = k.author_id
    UNION ALL
    SELECT b.copy_id, w.person_id, j.shown_connection, j.shown_id
    FROM tidy_joined j CROSS JOIN catalog_writer w ON w.connection_id = j.connection_id AND w.person_id = j.upstream_id
    CROSS JOIN catalog_book b ON b.connection_id = w.connection_id AND b.upstream_series = w.upstream_series
        AND b.upstream_chapter = w.upstream_chapter
    WHERE j.about = 'author'
        AND NOT EXISTS (SELECT 1 FROM copy_writer k WHERE k.copy_id = b.copy_id AND k.person_id = w.person_id);
