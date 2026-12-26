use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::utf16;
use wordperch_library_api::ReaderEdition;
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use super::{Draft, Input};

pub fn drafts(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Draft>> {
    db.prepare_cached(&format!(
        "SELECT {DRAFT_COLUMNS} FROM note_draft WHERE principal_id=? ORDER BY created_at DESC LIMIT 50"
    ))?
    .query_map([principal], draft)?
    .collect()
}

pub fn draft_book(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT book_id FROM note_draft WHERE id=? AND principal_id=?",
        [id, principal],
        |r| r.get(0),
    )
    .optional()
}

const DRAFT_COLUMNS: &str = "id, book_id, href, start_offset, end_offset, quote, body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=note_draft.edition_id AND c.href=note_draft.href
                AND c.utf16_offset<=note_draft.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), from_device, created_at, edition_id";

fn draft(r: &Row<'_>) -> rusqlite::Result<Draft> {
    Ok(Draft {
        id: r.get(0)?,
        book_id: r.get(1)?,
        href: r.get(2)?,
        start: r.get(3)?,
        end: r.get(4)?,
        quote: r.get(5)?,
        body: r.get(6)?,
        chapter: r.get(7)?,
        from_device: r.get(8)?,
        created_at: r.get(9)?,
        edition: r.get(10)?,
    })
}

pub fn save_draft(
    db: &Connection,
    at: ReaderEdition<'_>,
    input: &Input,
    device: Option<&str>,
    now: i64,
) -> Result<Draft> {
    let ReaderEdition {
        principal,
        book,
        edition,
    } = at;
    let id = input.id.as_deref().ok_or(Error::Failure("invalid_note"))?;
    let owner_of = |table: &str| -> rusqlite::Result<Option<String>> {
        db.query_row_cached(&format!("SELECT principal_id FROM {table} WHERE id=?"), [id], |r| {
            r.get(0)
        })
        .optional()
    };
    let note = owner_of("reader_note")?;
    if note.as_deref().is_some_and(|n| n != principal) {
        return Err(Error::Failure("invalid_note"));
    }
    let owner = owner_of("note_draft")?;
    if owner.as_deref().is_some_and(|o| o != principal) {
        return Err(Error::Failure("invalid_note"));
    }
    let (quote, body) = (utf16::trim(&input.quote), utf16::trim(&input.body));
    if note.is_none() && owner.is_none() {
        db.execute(
            "INSERT INTO note_draft(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            params![id, principal, book, edition, input.href, input.start, input.end, quote, body, input.chapter, device, now],
        )?;
    }
    let stored = db
        .query_row_cached(
            &format!("SELECT {DRAFT_COLUMNS} FROM note_draft WHERE id=? AND principal_id=?"),
            [id, principal],
            draft,
        )
        .optional()?;
    let chapter = super::printed(db, edition, &input.href, input.start)?;
    Ok(stored.unwrap_or_else(|| Draft {
        id: id.to_owned(),
        book_id: book.to_owned(),
        edition: edition.to_owned(),
        href: input.href.clone(),
        start: input.start,
        end: input.end,
        quote: quote.to_owned(),
        body: body.to_owned(),
        chapter,
        from_device: device.map(str::to_owned),
        created_at: now,
    }))
}
