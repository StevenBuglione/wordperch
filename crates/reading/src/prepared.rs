mod again;
mod notes;
mod service;

pub use again::{opened_again, settled};
pub use notes::carry_over;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::coverage::ReadRange;
use wordperch_core::reading::edition_map::{self, Texts};
use wordperch_core::utf16::utf16_len;
use wordperch_store::Result;

use crate::evidence;
pub use wordperch_reading_api::prepared::{Carried, Contents, Elsewhere, REUSABLE_TEXT_VERSIONS, Section};

const ABOUT_A_PAGE: u32 = 1_800;

pub fn prepared_from(db: &Connection, book: &str, digest: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT id, text_version FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version IN (?,?,?)
             AND NOT EXISTS (SELECT 1 FROM reading_resource r WHERE r.edition_id=reading_edition.id AND r.sha256='')
             AND (EXISTS (SELECT 1 FROM reading_block b WHERE b.edition_id=reading_edition.id)
                  OR NOT EXISTS (SELECT 1 FROM reading_resource r WHERE r.edition_id=reading_edition.id AND trim(r.text)<>''))",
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
    let inserted: String = db.query_row_cached(
        "SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?",
        params![book, digest, version],
        |r| r.get(0),
    )?;
    let mut resource = db.prepare_cached(
        "INSERT INTO reading_resource VALUES(?,?,?,?) ON CONFLICT(edition_id,href)
         DO UPDATE SET text=excluded.text,sha256=excluded.sha256 WHERE reading_resource.sha256=''",
    )?;
    for section in contents.sections {
        resource.execute(params![inserted, section.href, section.text, section.sha256])?;
    }
    let mut block = db.prepare_cached("INSERT OR IGNORE INTO reading_block VALUES(?,?,?,?,?,?,?)")?;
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

pub fn has_pages(db: &Connection, edition: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reading_page WHERE edition_id=?)",
        [edition],
        |r| r.get(0),
    )?)
}

pub fn keep_pages(db: &Connection, edition: &str, starts: &[(String, usize)]) -> Result<()> {
    let mut page = db.prepare_cached("INSERT OR IGNORE INTO reading_page VALUES(?,?,?,?)")?;
    for ((href, offset), number) in starts.iter().zip(0_i64..) {
        page.execute(params![
            edition,
            number,
            href,
            i64::try_from(*offset).unwrap_or(i64::MAX)
        ])?;
    }
    Ok(())
}

fn texts(db: &Connection, edition: &str) -> Result<Vec<(String, String)>> {
    Ok(db
        .prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default()))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) struct Others<'a> {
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

    pub(crate) fn section(&mut self, from: &str, href: &str) -> Result<Option<String>> {
        if !self.read.contains_key(from) {
            let read = texts(self.db, from)?;
            self.read.insert(from.to_owned(), read);
        }
        Ok(self
            .read
            .get(from)
            .and_then(|read| read.iter().rev().find(|(h, _)| h == href))
            .map(|(_, t)| t.clone()))
    }

    fn follow(&mut self, from: &str, texts: &Texts, href: &str, offset: i32) -> Result<Option<(String, i32)>> {
        Ok(self
            .section(from, href)?
            .and_then(|old| edition_map::place(&old, texts, href, offset)))
    }
}

struct Last {
    edition: String,
    href: String,
    offset: i32,
    saved_by: Option<String>,
    saved_at: i64,
    section_only: bool,
}

fn last_place(db: &Connection, principal: &str, book: &str, edition: &str) -> Result<Option<Last>> {
    Ok(db
        .query_row_cached(
            "SELECT c.edition_id, c.href, c.utf16_offset, c.saved_by, c.saved_at, c.section_only
             FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.principal_id=?1 AND c.edition_id<>?3
               AND (e.series_id=?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY c.section_only, c.saved_at DESC LIMIT 1",
            params![principal, book, edition],
            |r| {
                Ok(Last {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    offset: r.get(2)?,
                    saved_by: r.get(3)?,
                    saved_at: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    section_only: r.get(5)?,
                })
            },
        )
        .optional()?)
}

pub fn carry_places<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
) -> Result<Carried> {
    let sections = texts(db, edition)?;
    if sections.is_empty() {
        return Ok(Carried::default());
    }
    let texts = Texts::new(sections);
    let mut others = Others::new(db);
    let mut moved = carry_bookmarks::<L>(db, principal, book, edition, &texts, &mut others)?;
    crate::music::carry(db, principal, book, edition, &texts, &mut others)?;
    moved += carry_confirmed(db, principal, book, edition, &texts, &mut others)?;
    let own = own_place(db, principal, edition)?;
    let Some(last) = last_place(db, principal, book, edition)? else {
        return Ok(Carried {
            moved,
            lost_place: own.is_some_and(|own| own.section_only),
            elsewhere: None,
        });
    };
    if let Some(own) = &own
        && (last.section_only || last.saved_at <= own.saved_at)
    {
        return Ok(Carried {
            moved,
            lost_place: own.section_only,
            elsewhere: None,
        });
    }
    if let Some((href, offset)) = others.follow(&last.edition, &texts, &last.href, last.offset)? {
        if own.is_none_or(|own| (own.href.as_str(), own.offset) != (href.as_str(), offset)) {
            put(db, principal, edition, (&href, offset), &last, false)?;
            moved += 1;
        }
        return Ok(Carried {
            moved,
            lost_place: false,
            elsewhere: None,
        });
    }
    let section = others
        .section(&last.edition, &last.href)?
        .and_then(|old| edition_map::section(&old, &texts).map(|href| (href, utf16_len(&old))));
    let elsewhere = if let Some(own) = own.filter(|own| !own.section_only) {
        section.and_then(|(href, length)| another_place(&own, &last, &texts, href, length))
    } else {
        if let Some((href, _)) = section {
            put(db, principal, edition, (&href, 0), &last, true)?;
        }
        None
    };
    Ok(Carried {
        moved,
        lost_place: true,
        elsewhere,
    })
}

fn another_place(own: &Here, last: &Last, texts: &Texts, href: String, length: usize) -> Option<Elsewhere> {
    if href != own.href {
        return Some(Elsewhere { href, offset: 0 });
    }
    let here = i64::from(texts.length_of(&href)?);
    let there = i64::try_from(length).ok()?.max(1);
    let offset = i32::try_from(i64::from(last.offset).min(there) * here / there).ok()?;
    (own.offset.abs_diff(offset) > ABOUT_A_PAGE).then_some(Elsewhere { href, offset })
}

struct Here {
    href: String,
    offset: i32,
    saved_at: i64,
    section_only: bool,
}

fn own_place(db: &Connection, principal: &str, edition: &str) -> Result<Option<Here>> {
    Ok(db
        .query_row_cached(
            "SELECT href, utf16_offset, COALESCE(saved_at, 0), section_only FROM reading_checkpoint
             WHERE principal_id=? AND edition_id=?",
            params![principal, edition],
            |r| {
                Ok(Here {
                    href: r.get(0)?,
                    offset: r.get(1)?,
                    saved_at: r.get(2)?,
                    section_only: r.get(3)?,
                })
            },
        )
        .optional()?)
}

fn put(
    db: &Connection,
    principal: &str,
    edition: &str,
    (href, offset): (&str, i32),
    last: &Last,
    section_only: bool,
) -> Result<()> {
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by,section_only)
         VALUES(?1,?2,?3,?4,COALESCE((SELECT revision FROM reading_start WHERE principal_id=?1 AND edition_id=?2),1),
            CAST(strftime('%s','now') AS INTEGER),?5,?6)
         ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href,utf16_offset=excluded.utf16_offset,
            revision=revision+1,saved_at=excluded.saved_at,saved_by=excluded.saved_by,section_only=excluded.section_only",
        params![principal, edition, href, offset, last.saved_by, section_only],
    )?;
    Ok(())
}

fn carry_bookmarks<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    texts: &Texts,
    others: &mut Others<'_>,
) -> Result<i32> {
    let marks: Vec<(String, String, String, i32)> = db
        .prepare_cached(
            "SELECT id, edition_id, href, utf16_offset FROM reader_bookmark WHERE principal_id=?1 AND edition_id<>?3
               AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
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
            .query_row_cached(
                "SELECT 1 FROM reader_bookmark WHERE principal_id=?1 AND href=?3 AND utf16_offset=?4 AND id<>?5
                   AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
                params![principal, book, at_href, at, id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if taken {
            db.execute("DELETE FROM reader_bookmark WHERE id=?", [&id])?;
            continue;
        }
        let chapter = L::note_chapter(db, edition, &at_href)?;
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
        .prepare_cached(
            "SELECT c.edition_id, c.href, c.start_utf16, c.end_utf16 FROM confirmed_reading_range c JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.principal_id=?1 AND c.edition_id<>?3
               AND (e.series_id=?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY c.edition_id, c.href, c.start_utf16",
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
            .query_row_cached(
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
        .query_row_cached(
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
        .query_row_cached(
            "SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?",
            params![book, digest, wordperch_content::pdf::PDFBOX_TEXT_VERSION],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    else {
        return Ok(());
    };
    let Some((href, offset, saved_by)) = db
        .query_row_cached(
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
         VALUES(?1,?2,?3,?4,COALESCE((SELECT revision FROM reading_start WHERE principal_id=?1 AND edition_id=?2),1),
            CAST(strftime('%s','now') AS INTEGER),?5)
         ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href, utf16_offset=excluded.utf16_offset,
            revision=reading_checkpoint.revision+1, saved_at=excluded.saved_at, saved_by=excluded.saved_by,
            section_only=0",
        params![principal, older, at_href, at, saved_by],
    )?;
    Ok(())
}
