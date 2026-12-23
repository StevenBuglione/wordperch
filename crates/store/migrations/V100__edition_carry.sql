-- Reading carried between editions of one book (#188), described in docs/v2.0/platform/library-identity.md.
-- Where a note is in each edition it has been shown in, so going back to an edition shows it exactly where it was.
-- A row without a passage records that the reader left the note without a place in that edition.
CREATE TABLE reader_note_place (
    note_id TEXT NOT NULL REFERENCES reader_note(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    href TEXT,
    start_offset INTEGER,
    end_offset INTEGER,
    quote TEXT,
    chapter INTEGER,
    PRIMARY KEY (note_id, edition_id),
    CHECK ((href IS NULL) = (start_offset IS NULL) AND (href IS NULL) = (end_offset IS NULL) AND (href IS NULL) = (quote IS NULL))
) STRICT;
INSERT INTO reader_note_place(note_id, edition_id)
SELECT n.id, e.id FROM reader_note n JOIN reading_edition e ON e.series_id = n.book_id AND e.id <> n.edition_id
WHERE n.placement = 'left';

-- The edition of each book a reader opened last. Their notes are placed in it.
CREATE TABLE reader_open_edition (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    opened_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id)
) STRICT;

-- 1 while a place is only the section WordPerch matched. The reader's next saved place clears it.
ALTER TABLE reading_checkpoint ADD COLUMN section_only INTEGER NOT NULL DEFAULT 0 CHECK (section_only IN (0, 1));
