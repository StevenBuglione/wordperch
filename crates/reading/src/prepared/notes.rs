use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::edition_map::{self, Texts};
use wordperch_store::CachedReads as _;
use wordperch_store::Result;

use super::texts;

struct Passage {
    href: String,
    start: i32,
    end: i32,
    quote: String,
    chapter: Option<i32>,
}

enum Before {
    Placed(Passage),
    Left,
}

fn before(db: &Connection, note: &str, edition: &str) -> Result<Option<Before>> {
    Ok(db
        .query_row_cached(
            "SELECT href, start_offset, end_offset, quote, chapter FROM reader_note_place WHERE note_id=? AND edition_id=?",
            [note, edition],
            |r| {
                let Some(href) = r.get::<_, Option<String>>(0)? else {
                    return Ok(Before::Left);
                };
                Ok(Before::Placed(Passage {
                    href,
                    start: r.get(1)?,
                    end: r.get(2)?,
                    quote: r.get(3)?,
                    chapter: r.get(4)?,
                }))
            },
        )
        .optional()?)
}

fn utf16_units(text: &str) -> i32 {
    i32::try_from(text.encode_utf16().count()).unwrap_or(i32::MAX)
}

fn settle(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<()> {
    db.execute(
        "UPDATE reader_note SET placement=CASE WHEN EXISTS(
             SELECT 1 FROM reader_note_place p WHERE p.note_id=reader_note.id AND p.edition_id=?3 AND p.href IS NULL
         ) THEN 'left' END
         WHERE principal_id=?1 AND edition_id=?3 AND placement IS NOT NULL
           AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
        params![principal, book, edition],
    )?;
    Ok(())
}

pub fn carry_over<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    now: i64,
    opening: bool,
) -> Result<i32> {
    db.execute(
        "INSERT INTO reader_open_edition(principal_id, book_id, edition_id, opened_at) VALUES(?1,?2,?3,?4)
         ON CONFLICT(principal_id, book_id) DO UPDATE SET edition_id=excluded.edition_id, opened_at=max(opened_at,excluded.opened_at)",
        params![principal, book, edition, if opening { now } else { 0 }],
    )?;
    settle(db, principal, book, edition)?;
    let elsewhere: Vec<(String, String, i32, String)> = db
        .prepare_cached(
            "SELECT id, href, start_offset, quote FROM reader_note
             WHERE principal_id=?1 AND edition_id<>?3
               AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
        )?
        .query_map(params![principal, book, edition], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    if elsewhere.is_empty() {
        return Ok(0);
    }
    let sections = texts(db, edition)?;
    if sections.is_empty() {
        return Ok(0);
    }
    let texts = Texts::new(sections);
    let mut moved = 0;
    for (id, href, start, quote) in elsewhere {
        let passage = match before(db, &id, edition)? {
            Some(Before::Placed(passage)) => Some(passage),
            Some(Before::Left) => {
                db.execute("UPDATE reader_note SET placement='left' WHERE id=?", [&id])?;
                continue;
            }
            None => match edition_map::locate(&texts, &href, start, &quote) {
                Some((href, start)) => Some(Passage {
                    chapter: L::note_chapter(db, edition, &href)?,
                    href,
                    start,
                    end: start + utf16_units(&quote),
                    quote,
                }),
                None => None,
            },
        };
        let Some(passage) = passage else {
            db.execute("UPDATE reader_note SET placement='review' WHERE id=?", [&id])?;
            continue;
        };
        L::remember_note_place(db, &id)?;
        db.execute(
            "UPDATE reader_note SET edition_id=?, href=?, start_offset=?, end_offset=?, quote=?, chapter=?, placement=NULL, updated_at=?
             WHERE id=?",
            params![
                edition,
                passage.href,
                passage.start,
                passage.end,
                passage.quote,
                passage.chapter,
                now,
                id
            ],
        )?;
        moved += 1;
    }
    Ok(moved)
}
