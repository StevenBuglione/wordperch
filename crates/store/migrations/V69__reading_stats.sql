-- Reading statistics and goals (#140).
-- reader_reading_time: how long a reader spent reading each book, by hour, from the confirmed reading their device or
-- a paired TV already sends. Each accepted batch adds the time since the one before, capped so idle time doesn't count,
-- and the words it covered. Nothing else is tracked.
CREATE TABLE reader_reading_time (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    book_id TEXT NOT NULL,
    hour INTEGER NOT NULL CHECK (hour >= 0),
    millis INTEGER NOT NULL CHECK (millis BETWEEN 0 AND 3600000),
    words INTEGER NOT NULL CHECK (words >= 0),
    PRIMARY KEY (principal_id, book_id, hour)
);

-- reader_reading_goal: the reader's own optional goals. Nothing reminds them.
CREATE TABLE reader_reading_goal (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id),
    books_per_year INTEGER CHECK (books_per_year IS NULL OR books_per_year BETWEEN 1 AND 1000),
    minutes_per_day INTEGER CHECK (minutes_per_day IS NULL OR minutes_per_day BETWEEN 1 AND 1440),
    revision INTEGER NOT NULL CHECK (revision > 0),
    updated_at INTEGER NOT NULL
);
