-- Two lines in the notes on two different books that belong together, and one sentence that says why (#333). Each side
-- keeps its page and line, its book, where the book says it (JSON, as in notebook_block.sources) and those words.
-- places is a JSON list of {book, edition, section, offset}, as in notebook_block: the pair is shown only to someone
-- who has reached every one of them. A pair the reader removed stays without its words, so it is never made again.
CREATE TABLE notebook_pair (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    page_id TEXT NOT NULL REFERENCES notebook_page(id) ON DELETE CASCADE,
    block_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    source TEXT NOT NULL,
    quote TEXT NOT NULL,
    other_page_id TEXT NOT NULL REFERENCES notebook_page(id) ON DELETE CASCADE,
    other_block_id TEXT NOT NULL,
    other_book_id TEXT NOT NULL,
    other_source TEXT NOT NULL,
    other_quote TEXT NOT NULL,
    why TEXT NOT NULL,
    places TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    removed_at INTEGER,
    CHECK (page_id <> other_page_id AND book_id <> other_book_id)
);
CREATE INDEX notebook_pair_page ON notebook_pair(page_id);
CREATE INDEX notebook_pair_other_page ON notebook_pair(other_page_id);
CREATE INDEX notebook_pair_reader ON notebook_pair(principal_id, book_id);
