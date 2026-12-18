-- Chapters a reader has completed (#181): with Complete chapter at the end of a chapter in Page, or by reaching a
-- chapter's end in Focus, Listen or on the TV. A chapter can only be completed once it has been read through.
CREATE TABLE reader_chapter_completion (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    completed_at INTEGER NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('page', 'focus', 'listen', 'tv', 'coverage')),
    PRIMARY KEY (principal_id, edition_id, href),
    FOREIGN KEY (edition_id, href) REFERENCES reading_resource(edition_id, href)
);

-- Chapters already read through, from their first character to their last, count as completed.
INSERT OR IGNORE INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode)
SELECT r.principal_id, r.edition_id, r.href, CAST(strftime('%s', 'now') AS INTEGER), 'coverage'
FROM confirmed_reading_range r
JOIN (SELECT edition_id, href, MAX(end_utf16) AS last FROM reading_block GROUP BY edition_id, href) b
    ON b.edition_id = r.edition_id AND b.href = r.href
WHERE r.start_utf16 = 0 AND b.last > 0 AND r.end_utf16 >= b.last;
