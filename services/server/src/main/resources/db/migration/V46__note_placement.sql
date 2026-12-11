-- When Kavita replaces a book's file, a note moves to the new text if its passage is still there word for word.
-- Otherwise it keeps its old place and waits for the reader: 'review' until they pick a spot or leave it, 'left' after.
ALTER TABLE reader_note ADD COLUMN placement TEXT;
