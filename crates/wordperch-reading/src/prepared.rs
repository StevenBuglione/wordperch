use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::Result;
use wordperch_domain::reading::coverage::ReadRange;
use wordperch_domain::reading::edition_map::{self, Texts};
use wordperch_library::notes;

use crate::evidence;

pub const REUSABLE_TEXT_VERSIONS: [&str; 3] = ["wp-epub-text-1", "wp-kepub-1", "wp-fb2-1"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub href: String,
    pub text: String,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct Contents<'a> {
    pub sections: &'a [Section],
    pub blocks: &'a [wordperch_content::blocks::Block],
    pub metadata: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Carried {
    pub moved: i32,
    pub lost_place: bool,
}

pub fn prepared_from(db: &Connection, book: &str, digest: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row(
            "SELECT id, text_version FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version IN (?,?,?)",
            params![
                book,
                digest,
                REUSABLE_TEXT_VERSIONS[0],
                REUSABLE_TEXT_VERSIONS[1],
                REUSABLE_TEXT_VERSIONS[2]
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn store(
    db: &Connection,
    id: &str,
    book: &str,
    digest: &str,
    version: &str,
    contents: &Contents<'_>,
) -> Result<String> {
    db.execute(
        "INSERT OR IGNORE INTO reading_edition VALUES(?,?,?,?)",
        params![id, book, digest, version],
    )?;
    let inserted: String = db.query_row(
        "SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?",
        params![book, digest, version],
        |r| r.get(0),
    )?;
    let mut resource = db.prepare("INSERT OR IGNORE INTO reading_resource VALUES(?,?,?,?)")?;
    for section in contents.sections {
        resource.execute(params![inserted, section.href, section.text, section.sha256])?;
    }
    let mut block = db.prepare("INSERT OR IGNORE INTO reading_block VALUES(?,?,?,?,?,?,?)")?;
    for b in contents.blocks {
        block.execute(params![
            inserted,
            b.id,
            b.href,
            i64::try_from(b.spine_index).unwrap_or(i64::MAX),
            i64::try_from(b.start).unwrap_or(i64::MAX),
            i64::try_from(b.end).unwrap_or(i64::MAX),
            b.sha256
        ])?;
    }
    db.execute(
        "INSERT OR IGNORE INTO edition_metadata VALUES(?,?)",
        params![inserted, contents.metadata],
    )?;
    Ok(inserted)
}

fn texts(db: &Connection, edition: &str) -> Result<Vec<(String, String)>> {
    Ok(db
        .prepare("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default()))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

struct Others<'a> {
    db: &'a Connection,
    read: HashMap<String, Vec<(String, String)>>,
}

impl<'a> Others<'a> {
    fn new(db: &'a Connection) -> Self {
        Self {
            db,
            read: HashMap::new(),
        }
    }

    fn section(&mut self, from: &str, href: &str) -> Result<Option<String>> {
        if !self.read.contains_key(from) {
            let read = texts(self.db, from)?;
            self.read.insert(from.to_owned(), read);
        }
        Ok(self.read[from]
            .iter()
            .rev()
            .find(|(h, _)| h == href)
            .map(|(_, t)| t.clone()))
    }

    fn follow(&mut self, from: &str, texts: &Texts, href: &str, offset: i32) -> Result<Option<(String, i32)>> {
        Ok(self
            .section(from, href)?
            .and_then(|old| edition_map::place(&old, texts, href, offset)))
    }
}

fn utf16_units(text: &str) -> i32 {
    i32::try_from(text.encode_utf16().count()).unwrap_or(i32::MAX)
}

pub fn carry_over(db: &Connection, principal: &str, book: &str, edition: &str, now: i64) -> Result<i32> {
    let old: Vec<(String, String, i32, String)> = db
        .prepare(
            "SELECT id, href, start_offset, quote FROM reader_note
             WHERE principal_id=? AND book_id=? AND edition_id<>? AND COALESCE(placement,'')<>'left'",
        )?
        .query_map(params![principal, book, edition], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    db.execute(
        "UPDATE reader_note SET placement=NULL WHERE principal_id=? AND book_id=? AND edition_id=? AND placement='review'",
        params![principal, book, edition],
    )?;
    if old.is_empty() {
        return Ok(0);
    }
    let sections = texts(db, edition)?;
    if sections.is_empty() {
        return Ok(0);
    }
    let texts = Texts::new(sections);
    let mut moved = 0;
    for (id, href, start, quote) in old {
        if let Some((at_href, at)) = edition_map::locate(&texts, &href, start, &quote) {
            let chapter = notes::chapter(db, edition, &at_href)?;
            db.execute(
                "UPDATE reader_note SET edition_id=?, href=?, start_offset=?, end_offset=?, quote=COALESCE(?, quote), chapter=?, placement=NULL, updated_at=?
                 WHERE id=?",
                params![edition, at_href, at, at + utf16_units(&quote), None::<String>, chapter, now, id],
            )?;
            moved += 1;
        } else {
            db.execute("UPDATE reader_note SET placement='review' WHERE id=?", [&id])?;
        }
    }
    Ok(moved)
}

struct Last {
    edition: String,
    href: String,
    offset: i32,
    saved_by: Option<String>,
    saved_at: i64,
    same_pdf: bool,
}

fn last_place(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<Option<Last>> {
    Ok(db
        .query_row(
            "SELECT c.edition_id, c.href, c.utf16_offset, c.saved_by, c.saved_at,
                    e.source_sha256 = (SELECT source_sha256 FROM reading_edition WHERE id=?) AND e.text_version LIKE 'wp-pdf-text-%'
             FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.principal_id=? AND e.series_id=? AND c.edition_id<>? ORDER BY c.saved_at DESC LIMIT 1",
            params![edition, principal, book, edition],
            |r| {
                Ok(Last {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    offset: r.get(2)?,
                    saved_by: r.get(3)?,
                    saved_at: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    same_pdf: r.get::<_, Option<i64>>(5)?.unwrap_or(0) != 0,
                })
            },
        )
        .optional()?)
}

pub fn carry_places(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<Carried> {
    let sections = texts(db, edition)?;
    if sections.is_empty() {
        return Ok(Carried::default());
    }
    let texts = Texts::new(sections);
    let mut others = Others::new(db);
    let mut moved = carry_bookmarks(db, principal, book, edition, &texts, &mut others)?;
    let own_saved_at: Option<Option<i64>> = db
        .query_row(
            "SELECT saved_at FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
            params![principal, edition],
            |r| r.get(0),
        )
        .optional()?;
    let own_saved_at = own_saved_at.map(|s| s.unwrap_or(0));
    moved += carry_confirmed(db, principal, book, edition, &texts, &mut others)?;
    let last = last_place(db, principal, book, edition)?;
    let mut lost_place = false;
    if let (Some(own), Some(last)) = (own_saved_at, &last)
        && last.same_pdf
        && last.saved_at > own
        && let Some((href, offset)) = others.follow(&last.edition, &texts, &last.href, last.offset)?
    {
        db.execute(
            "UPDATE reading_checkpoint SET href=?, utf16_offset=?, revision=revision+1, saved_at=CAST(strftime('%s','now') AS INTEGER), saved_by=?
             WHERE principal_id=? AND edition_id=?",
            params![href, offset, last.saved_by, principal, edition],
        )?;
        moved += 1;
    }
    if own_saved_at.is_none()
        && let Some(last) = last
    {
        let found = others.follow(&last.edition, &texts, &last.href, last.offset)?;
        let place = match &found {
            Some(place) => Some(place.clone()),
            None => others
                .section(&last.edition, &last.href)?
                .and_then(|old| edition_map::section(&old, &texts))
                .map(|href| (href, 0)),
        };
        lost_place = found.is_none();
        if let Some((href, offset)) = place {
            db.execute(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
                 VALUES(?,?,?,?,1,CAST(strftime('%s','now') AS INTEGER),?)",
                params![principal, edition, href, offset, last.saved_by],
            )?;
        }
        if found.is_some() {
            moved += 1;
        }
    }
    Ok(Carried { moved, lost_place })
}

fn carry_bookmarks(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    texts: &Texts,
    others: &mut Others<'_>,
) -> Result<i32> {
    let marks: Vec<(String, String, String, i32)> = db
        .prepare(
            "SELECT id, edition_id, href, utf16_offset FROM reader_bookmark WHERE principal_id=? AND book_id=? AND edition_id<>?",
        )?
        .query_map(params![principal, book, edition], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (id, from, href, offset) in marks {
        let Some((at_href, at)) = others.follow(&from, texts, &href, offset)? else {
            continue;
        };
        let taken = db
            .query_row(
                "SELECT 1 FROM reader_bookmark WHERE principal_id=? AND book_id=? AND href=? AND utf16_offset=? AND id<>?",
                params![principal, book, at_href, at, id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if taken {
            db.execute("DELETE FROM reader_bookmark WHERE id=?", [&id])?;
            continue;
        }
        let chapter = notes::chapter(db, edition, &at_href)?;
        db.execute(
            "UPDATE reader_bookmark SET edition_id=?, href=?, utf16_offset=?, chapter=? WHERE id=?",
            params![edition, at_href, at, chapter, id],
        )?;
        moved += 1;
    }
    Ok(moved)
}

fn carry_confirmed(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    texts: &Texts,
    others: &mut Others<'_>,
) -> Result<i32> {
    let ranges: Vec<(String, String, i32, i32)> = db
        .prepare(
            "SELECT c.edition_id, c.href, c.start_utf16, c.end_utf16 FROM confirmed_reading_range c JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.principal_id=? AND e.series_id=? AND c.edition_id<>? ORDER BY c.edition_id, c.href, c.start_utf16",
        )?
        .query_map(params![principal, book, edition], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut carried = 0;
    for (from, href, start, end) in ranges {
        let Some(old) = others.section(&from, &href)? else {
            continue;
        };
        let Some((at_href, at_start, at_end)) = edition_map::range(&old, texts, &href, start, end) else {
            continue;
        };
        let text = db
            .query_row(
                "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
                params![edition, at_href],
                |r| r.get::<_, Option<String>>(0),
            )?
            .unwrap_or_default();
        evidence::save_range(
            db,
            principal,
            edition,
            &at_href,
            &text,
            ReadRange {
                start: at_start,
                end: at_end,
            },
        )?;
        carried += 1;
    }
    Ok(carried)
}

pub fn write_through(db: &Connection, principal: &str, edition: &str) -> Result<()> {
    let Some((book, digest, version)) = db
        .query_row(
            "SELECT series_id, source_sha256, text_version FROM reading_edition WHERE id=?",
            [edition],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
        )
        .optional()?
    else {
        return Ok(());
    };
    if version != wordperch_content::pdf::TEXT_VERSION {
        return Ok(());
    }
    let Some(older) = db
        .query_row(
            "SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?",
            params![book, digest, wordperch_content::pdf::PDFBOX_TEXT_VERSION],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    else {
        return Ok(());
    };
    let Some((href, offset, saved_by)) = db
        .query_row(
            "SELECT href, utf16_offset, saved_by FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
            params![principal, edition],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i32>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(());
    };
    let Some(text) = crate::position::section_text(db, edition, &href)? else {
        return Ok(());
    };
    let target = Texts::new(texts(db, &older)?);
    let Some((at_href, at)) = edition_map::place(&text, &target, &href, offset) else {
        return Ok(());
    };
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
         VALUES(?,?,?,?,1,CAST(strftime('%s','now') AS INTEGER),?)
         ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href, utf16_offset=excluded.utf16_offset,
            revision=reading_checkpoint.revision+1, saved_at=excluded.saved_at, saved_by=excluded.saved_by",
        params![principal, older, at_href, at, saved_by],
    )?;
    Ok(())
}
