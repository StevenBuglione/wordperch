//! A reader's bookmarks (Kotlin `ReaderBookmarkStore`): listing them in one book, marking a place, and removing one.
//! Marking a place needs the book's edition, which the server may prepare first (M6); the caller finds it.

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

/// Bookmarks one reader may keep in one book.
const MAX_PER_BOOK: i64 = 500;

/// How far down a scanned page a bookmark may sit, in ten-thousandths (`SCAN_PAGE_DEPTH`).
pub const SCAN_PAGE_DEPTH: usize = 10_000;

/// `ReaderBookmark`, in Kotlin's field order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub offset: i32,
    pub excerpt: String,
    pub chapter: Option<i32>,
    pub created_at: i64,
}

/// `ReaderBookmarkInput`, read as strictly as Kotlin's `Json` reads it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub href: String,
    pub offset: i32,
    pub excerpt: String,
}

const COLUMNS: &str = "id, book_id, href, utf16_offset, excerpt, chapter, created_at";

fn read(r: &Row<'_>) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: r.get(0)?,
        book_id: r.get(1)?,
        href: r.get(2)?,
        offset: r.get(3)?,
        excerpt: r.get(4)?,
        chapter: r.get(5)?,
        created_at: r.get(6)?,
    })
}

/// A section named in 1 to 1,024 units, a place in it, and an excerpt of at most 400 with no NUL.
pub fn validate(input: &Input) -> Result<()> {
    let ok = (1..=1024).contains(&kotlin::utf16_len(&input.href))
        && input.offset >= 0
        && !kotlin::is_blank(&input.excerpt)
        && kotlin::utf16_len(&input.excerpt) <= 400
        && !input.excerpt.contains('\0');
    if ok {
        Ok(())
    } else {
        Err(Error::Failure("invalid_bookmark"))
    }
}

/// A scanned PDF's or a comic's page (`pdf-page-\d{4,}|comic-page-\d{4,}`, whole): no text, so a bookmark on it
/// says how far down the page it is.
pub fn scan_page(href: &str) -> bool {
    ["pdf-page-", "comic-page-"].iter().any(|prefix| {
        href.strip_prefix(prefix)
            .is_some_and(|digits| digits.len() >= 4 && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// The reader's bookmarks in `book`, in reading order.
pub fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Bookmark>> {
    db.prepare(&format!(
        "SELECT {COLUMNS} FROM reader_bookmark WHERE principal_id=? AND book_id=? ORDER BY href, utf16_offset"
    ))?
    .query_map([principal, book], read)?
    .collect()
}

/// Java's `\s+` replaced by one space: runs of ASCII whitespace only.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !run {
                out.push(' ');
            }
            run = true;
        } else {
            out.push(c);
            run = false;
        }
    }
    out
}

/// Marks a place in the reader's copy of `book`; the same place again answers with the bookmark already there.
pub fn insert(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    input: &Input,
    chapter: Option<i32>,
    now: i64,
) -> Result<Bookmark> {
    let existing = db
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM reader_bookmark WHERE principal_id=? AND book_id=? AND href=? AND utf16_offset=?"
            ),
            params![principal, book, input.href, input.offset],
            read,
        )
        .optional()?;
    if let Some(existing) = existing {
        return Ok(existing);
    }
    let count: i64 = db.query_row(
        "SELECT count(*) FROM reader_bookmark WHERE principal_id=? AND book_id=?",
        [principal, book],
        |r| r.get(0),
    )?;
    if count >= MAX_PER_BOOK {
        return Err(Error::Failure("too_many_bookmarks"));
    }
    let id = wordperch_accounts::uuid()?;
    let excerpt = kotlin::trim(&one_line(&input.excerpt)).to_owned();
    db.execute(
        "INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at) VALUES(?,?,?,?,?,?,?,?,?)",
        params![id, principal, book, edition, input.href, input.offset, excerpt, chapter, now],
    )?;
    Ok(Bookmark {
        id,
        book_id: book.to_owned(),
        href: input.href.clone(),
        offset: input.offset,
        excerpt,
        chapter,
        created_at: now,
    })
}

/// Removes one of the reader's bookmarks.
pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
    let gone = db.execute(
        "DELETE FROM reader_bookmark WHERE id=? AND principal_id=?",
        [id, principal],
    )?;
    if gone == 0 {
        return Err(Error::Failure("bookmark_not_found"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanned_pages_and_excerpts() {
        assert!(scan_page("pdf-page-0001") && scan_page("comic-page-12345"));
        assert!(!scan_page("pdf-page-001") && !scan_page("pdf-page-00a1") && !scan_page("x-pdf-page-0001"));
        assert_eq!(
            one_line("  The\n\tlantern \u{a0} burned "),
            " The lantern \u{a0} burned "
        );
    }
}
