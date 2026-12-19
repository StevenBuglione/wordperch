-- Fonts a reader adds for their own reading (#144). Each row is one checked font file, kept as plain OpenType so every
-- device can load it as it is; WOFF and WOFF2 uploads are unpacked first. Only the reader's own sessions and paired TV
-- fetch a font. Fonts never go into exports, other readers' lists, the owner's views or Kavita, and deleting the
-- profile removes them. A reader's files that share a family make one typeface.
CREATE TABLE reader_font (
    id TEXT PRIMARY KEY CHECK (length(id) BETWEEN 8 AND 64),
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    family TEXT NOT NULL CHECK (length(family) BETWEEN 1 AND 80),
    style TEXT NOT NULL CHECK (length(style) BETWEEN 1 AND 40),
    weight INTEGER NOT NULL CHECK (weight BETWEEN 1 AND 1000),
    italic INTEGER NOT NULL CHECK (italic IN (0, 1)),
    variable INTEGER NOT NULL CHECK (variable IN (0, 1)),
    format TEXT NOT NULL CHECK (format IN ('ttf', 'otf', 'woff', 'woff2')),
    file_name TEXT NOT NULL CHECK (length(file_name) BETWEEN 1 AND 200),
    scripts TEXT NOT NULL,
    size INTEGER NOT NULL CHECK (size > 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    data BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (principal_id, sha256)
);
CREATE INDEX reader_font_principal ON reader_font(principal_id, family);
