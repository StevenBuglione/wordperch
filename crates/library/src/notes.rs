mod drafts;
mod review;
mod revisions;
mod service;

pub use drafts::{draft_book, drafts, save_draft};
pub use review::reviews;
pub(crate) use revisions::Absorbed;
pub use revisions::{Kept, Revised, change, commit, restore, revisions};
use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::utf16;
use wordperch_library_api::ReaderEdition;
pub use wordperch_library_api::notes::{Draft, Input, Note, Noted, Place, Review, Revision, Revisions, Spot};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

pub(crate) const COLUMNS: &str = "id, book_id, href, start_offset, end_offset, quote, body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note.edition_id AND c.href=reader_note.href
                AND c.utf16_offset<=reader_note.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), created_at, updated_at, placement, revision, edition_id, author";

pub(crate) fn read(r: &Row<'_>) -> rusqlite::Result<(Note, String)> {
    Ok((
        Note {
            id: r.get(0)?,
            book_id: r.get(1)?,
            href: r.get(2)?,
            start: r.get(3)?,
            end: r.get(4)?,
            quote: r.get(5)?,
            body: r.get(6)?,
            chapter: r.get(7)?,
            created_at: r.get(8)?,
            updated_at: r.get(9)?,
            placement: r.get(10)?,
            revision: r.get(11)?,
            author: r.get(13)?,
        },
        r.get(12)?,
    ))
}

pub fn one(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<(Note, String)>> {
    db.query_row_cached(
        &format!("SELECT {COLUMNS} FROM reader_note WHERE id=? AND principal_id=?"),
        [id, principal],
        read,
    )
    .optional()
}

pub fn noted_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Noted>> {
    db.prepare_cached(
        "SELECT book_id, count(*), max(updated_at) FROM reader_note WHERE principal_id=? GROUP BY book_id",
    )?
    .query_map([principal], |r| {
        Ok(Noted {
            book: r.get(0)?,
            notes: r.get(1)?,
            updated_at: r.get(2)?,
        })
    })?
    .collect()
}

pub fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Note>> {
    let canonical = crate::works::canonical(db, book)?;
    let book = canonical.as_str();
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM reader_note WHERE principal_id=? AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2)) ORDER BY href, start_offset"
    ))?
    .query_map([principal, book], |r| read(r).map(|(note, _)| note))?
    .collect()
}

pub fn delete(db: &Connection, principal: &str, id: &str, expected: Option<i32>) -> Result<()> {
    if let Some(expected) = expected {
        let (note, _) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
        if note.revision != expected {
            return Err(Error::Failure("note_changed"));
        }
    }
    let gone = db.execute("DELETE FROM reader_note WHERE id=? AND principal_id=?", [id, principal])?;
    for (table, column) in [
        ("reader_note_revision", "note_id"),
        ("reader_note_absorbed", "into_id"),
        ("note_suggestion", "note_id"),
    ] {
        db.execute(
            &format!("DELETE FROM {table} WHERE {column}=? AND principal_id=?"),
            [id, principal],
        )?;
    }
    if gone == 0 {
        return Err(Error::Failure("note_not_found"));
    }
    Ok(())
}

pub fn discard_draft(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM note_draft WHERE id=? AND principal_id=?", [id, principal])?;
    Ok(())
}

pub fn book_of(db: &Connection, note: &str) -> Result<String> {
    db.query_row_cached("SELECT book_id FROM reader_note WHERE id=?", [note], |r| r.get(0))
        .optional()?
        .ok_or(Error::Failure("note_not_found"))
}

fn opened_edition(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT edition_id FROM reader_open_edition WHERE principal_id=?1
           AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
         ORDER BY opened_at DESC LIMIT 1",
        [principal, book],
        |r| r.get(0),
    )
    .optional()
}

pub fn edition_for(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Option<String>> {
    let canonical = crate::works::canonical(db, book)?;
    let book = canonical.as_str();
    if let Some(opened) = opened_edition(db, principal, book)? {
        return Ok(Some(opened));
    }
    db.query_row_cached(
        "SELECT e.id FROM reading_edition e
         LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?1
         WHERE e.series_id = ?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id = ?2)
         ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC, c.saved_at DESC, e.rowid DESC
         LIMIT 1",
        [principal, book],
        |r| r.get(0),
    )
    .optional()
}

const AUTHOR_CHARS: usize = 60;

const CHAPTER_MIN_CHARS: i64 = 1000;

pub fn chapter(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<i32>> {
    let sections = db
        .prepare_cached("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0)))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !sections.iter().any(|(h, _)| h == href) {
        return Ok(None);
    }
    let mut chapter = 0;
    for (h, length) in &sections {
        if *length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if h == href {
            break;
        }
    }
    Ok(Some(chapter.max(1)))
}

pub(crate) fn printed(db: &Connection, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<i32>> {
    let number = db
        .query_row_cached(
            "SELECT number FROM reading_chapter WHERE edition_id=? AND href=? AND utf16_offset<=?
             ORDER BY utf16_offset DESC LIMIT 1",
            params![edition, href, offset],
            |r| r.get(0),
        )
        .optional()?;
    Ok(number.flatten())
}

pub fn section(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .map(Option::unwrap_or_default))
}

fn owned(db: &Connection, principal: &str, note: &str) -> Result<()> {
    let owner: Option<String> = db
        .query_row_cached("SELECT principal_id FROM reader_note WHERE id=?", [note], |r| r.get(0))
        .optional()?;
    if owner.as_deref() == Some(principal) {
        Ok(())
    } else {
        Err(Error::Failure("note_not_found"))
    }
}

fn valid_offsets(units: &[u16], start: usize, end: usize) -> bool {
    let boundary = |at: usize| {
        let pair = at.checked_sub(1).and_then(|before| units.get(before..=at));
        !matches!(pair, Some(&[high, low]) if (0xD800..=0xDBFF).contains(&high) && (0xDC00..=0xDFFF).contains(&low))
    };
    start <= end && end <= units.len() && boundary(start) && boundary(end)
}

pub(crate) fn remember(db: &Connection, note: &str) -> Result<()> {
    db.execute(
        "INSERT INTO reader_note_place(note_id, edition_id, href, start_offset, end_offset, quote, chapter)
         SELECT n.id, n.edition_id, n.href, n.start_offset, n.end_offset, n.quote, n.chapter
         FROM reader_note n JOIN reading_edition e ON e.id=n.edition_id WHERE n.id=?
         ON CONFLICT(note_id, edition_id) DO UPDATE SET href=excluded.href, start_offset=excluded.start_offset,
            end_offset=excluded.end_offset, quote=excluded.quote, chapter=excluded.chapter",
        [note],
    )?;
    Ok(())
}

fn forget_place(db: &Connection, note: &str, edition: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_note_place WHERE note_id=? AND edition_id=?",
        [note, edition],
    )?;
    Ok(())
}

pub fn place(db: &Connection, principal: &str, note: &str, edition: &str, spot: &Place, now: i64) -> Result<Note> {
    owned(db, principal, note)?;
    let text = section(db, edition, &spot.href)?.ok_or(Error::Failure("invalid_note"))?;
    let units: Vec<u16> = text.encode_utf16().collect();
    let (Ok(start), Ok(end)) = (usize::try_from(spot.start), usize::try_from(spot.end)) else {
        return Err(Error::Failure("invalid_note"));
    };
    if end <= start || end > units.len() || end - start > 20_000 || !valid_offsets(&units, start, end) {
        return Err(Error::Failure("invalid_note"));
    }
    let passage = utf16::from_units(units.get(start..end).ok_or(Error::Failure("invalid_note"))?);
    let quote = utf16::take(utf16::trim(&passage), 4000).into_owned();
    if utf16::is_blank(&quote) {
        return Err(Error::Failure("invalid_note"));
    }
    let chapter = chapter(db, edition, &spot.href)?;
    remember(db, note)?;
    forget_place(db, note, edition)?;
    db.execute(
        "UPDATE reader_note SET edition_id=?, href=?, start_offset=?, end_offset=?, quote=COALESCE(?, quote), chapter=?, placement=NULL, updated_at=?
         WHERE id=?",
        params![edition, spot.href, spot.start, spot.end, quote, chapter, now, note],
    )?;
    let book = book_of(db, note)?;
    for_book(db, principal, &book)?
        .into_iter()
        .find(|n| n.id == note)
        .ok_or(Error::Failure("note_not_found"))
}

pub fn leave(db: &Connection, principal: &str, note: &str) -> Result<()> {
    owned(db, principal, note)?;
    if let Some(edition) = edition_for(db, principal, &book_of(db, note)?)? {
        forget_place(db, note, &edition)?;
        db.execute(
            "INSERT INTO reader_note_place(note_id, edition_id) VALUES(?,?)",
            [note, &edition],
        )?;
    }
    db.execute("UPDATE reader_note SET placement='left' WHERE id=?", [note])?;
    Ok(())
}

fn note_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn author_name(name: &str) -> bool {
    !utf16::is_blank(name) && utf16::utf16_len(name) <= AUTHOR_CHARS && !name.chars().any(char::is_control)
}

pub fn validate(input: &Input) -> Result<()> {
    let span_ok = input.start >= 0 && input.end > input.start && input.end - input.start <= 20_000;
    let ok = (1..=1024).contains(&utf16::utf16_len(&input.href))
        && span_ok
        && !utf16::is_blank(&input.quote)
        && utf16::utf16_len(&input.quote) <= 4000
        && utf16::utf16_len(&input.body) <= 8000
        && !input.body.contains('\0')
        && !input.quote.contains('\0')
        && input.author.as_deref().is_none_or(author_name)
        && input.id.as_deref().is_none_or(note_id);
    if ok {
        Ok(())
    } else {
        Err(Error::Failure("invalid_note"))
    }
}

pub fn section_length(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<usize>> {
    Ok(section(db, edition, href)?.map(|text| utf16::utf16_len(&text)))
}

pub fn has_edition(db: &Connection, book: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM reading_edition WHERE series_id=? LIMIT 1",
            [book],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn insert(db: &Connection, principal: &str, book: &str, edition: &str, input: &Input, now: i64) -> Result<Note> {
    let at = ReaderEdition {
        principal,
        book,
        edition,
    };
    insert_as(db, at, input, now, true)
}

pub fn insert_quietly(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    input: &Input,
    now: i64,
) -> Result<Note> {
    let at = ReaderEdition {
        principal,
        book,
        edition,
    };
    insert_as(db, at, input, now, false)
}

fn insert_as(db: &Connection, at: ReaderEdition<'_>, input: &Input, now: i64, emit: bool) -> Result<Note> {
    let ReaderEdition {
        principal,
        book,
        edition,
    } = at;
    if let Some(id) = &input.id {
        let owner: Option<String> = db
            .query_row_cached("SELECT principal_id FROM reader_note WHERE id=?", [id], |r| r.get(0))
            .optional()?;
        if owner.as_deref() == Some(principal) {
            let stored = db.query_row_cached(&format!("SELECT {COLUMNS} FROM reader_note WHERE id=?"), [id], read)?;
            return Ok(stored.0);
        }
        if owner.is_some() {
            return Err(Error::Failure("invalid_note"));
        }
        let into: Option<String> = db
            .query_row_cached(
                "SELECT into_id FROM reader_note_absorbed WHERE id=? AND principal_id=?",
                [id, principal],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(into) = into
            && let Some((found, _)) = one(db, principal, &into)?
        {
            return Ok(found);
        }
    }
    let id = match &input.id {
        Some(id) => id.clone(),
        None => wordperch_store::uuid()?,
    };
    discard_draft(db, principal, &id)?;
    let (quote, body) = (utf16::trim(&input.quote), utf16::trim(&input.body));
    db.execute(
        "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, author)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![id, principal, book, edition, input.href, input.start, input.end, quote, body, input.chapter, now, now, input.author],
    )?;
    if emit {
        let kind = if utf16::is_blank(&input.body) {
            crate::events::HIGHLIGHT_CREATED
        } else {
            crate::events::NOTE_CREATED
        };
        let data = serde_json::json!({ "note": id }).to_string();
        crate::events::emit(
            db,
            crate::events::Event {
                principal,
                kind,
                subject: &id,
                book,
                data: &data,
            },
            now,
        )?;
    }
    Ok(Note {
        id,
        book_id: book.to_owned(),
        href: input.href.clone(),
        start: input.start,
        end: input.end,
        quote: quote.to_owned(),
        body: body.to_owned(),
        chapter: printed(db, edition, &input.href, input.start)?,
        created_at: now,
        updated_at: now,
        placement: None,
        revision: 1,
        author: input.author.clone(),
    })
}
