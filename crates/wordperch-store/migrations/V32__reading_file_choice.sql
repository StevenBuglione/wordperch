-- A Kavita series can hold several books, one file each. The file a reader chose to read in a series.
CREATE TABLE reading_file_choice (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    series_id TEXT NOT NULL REFERENCES library_series(id),
    upstream_chapter INTEGER NOT NULL,
    edition_id TEXT REFERENCES reading_edition(id),
    PRIMARY KEY (principal_id, series_id)
);
