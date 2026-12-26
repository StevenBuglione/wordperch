mod service;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::utf16;
use wordperch_library_api::ReaderEdition;
pub use wordperch_library_api::bookmarks::{Bookmark, Input, SCAN_PAGE_DEPTH};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

const MAX_PER_BOOK: i64 = 500;

const COLUMNS: &str = "id, book_id, href, utf16_offset, excerpt, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_bookmark.edition_id AND c.href=reader_bookmark.href
                AND c.utf16_offset<=reader_bookmark.utf16_offset ORDER BY c.utf16_offset DESC LIMIT 1), created_at, edition_id";

fn read(r: &Row<'_>) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: r.get(0)?,
        book_id: r.get(1)?,
        href: r.get(2)?,
        offset: r.get(3)?,
        excerpt: r.get(4)?,
        chapter: r.get(5)?,
        created_at: r.get(6)?,
        edition: r.get(7)?,
        chapter_title: None,
    })
}

pub fn validate(input: &Input) -> Result<()> {
    let ok = (1..=1024).contains(&utf16::utf16_len(&input.href))
        && input.offset >= 0
        && !utf16::is_blank(&input.excerpt)
        && utf16::utf16_len(&input.excerpt) <= 400
        && !input.excerpt.contains('\0');
    if ok {
        Ok(())
    } else {
        Err(Error::Failure("invalid_bookmark"))
    }
}

pub fn scan_page(href: &str) -> bool {
    ["pdf-page-", "comic-page-"].iter().any(|prefix| {
        href.strip_prefix(prefix)
            .is_some_and(|digits| digits.len() >= 4 && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Bookmark>> {
    let canonical = crate::works::canonical(db, book)?;
    let book = canonical.as_str();
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM reader_bookmark WHERE principal_id=? AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2)) ORDER BY href, utf16_offset"
    ))?
    .query_map([principal, book], read)?
    .collect()
}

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

pub fn insert(
    db: &Connection,
    at: ReaderEdition<'_>,
    input: &Input,
    chapter: Option<i32>,
    now: i64,
) -> Result<Bookmark> {
    let ReaderEdition {
        principal,
        book,
        edition,
    } = at;
    let existing = db
        .query_row_cached(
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
    let count: i64 = db.query_row_cached(
        "SELECT count(*) FROM reader_bookmark WHERE principal_id=? AND book_id=?",
        [principal, book],
        |r| r.get(0),
    )?;
    if count >= MAX_PER_BOOK {
        return Err(Error::Failure("too_many_bookmarks"));
    }
    let id = wordperch_store::uuid()?;
    let excerpt = utf16::trim(&one_line(&input.excerpt)).to_owned();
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
        chapter: crate::notes::printed(db, edition, &input.href, input.offset)?,
        created_at: now,
        edition: edition.to_owned(),
        chapter_title: None,
    })
}

pub fn book_of(db: &Connection, principal: &str, id: &str) -> Result<String> {
    db.query_row_cached(
        "SELECT book_id FROM reader_bookmark WHERE id=? AND principal_id=?",
        [id, principal],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(Error::Failure("bookmark_not_found"))
}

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
