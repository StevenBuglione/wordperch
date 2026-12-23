mod archive;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::reading::edition_map::{self, Texts};
use wordperch_reading_api::music::{Choice, Chosen, Kind, MOST_CHAPTERS, Part};
use wordperch_store::{CachedReads as _, Error, Result};

use crate::prepared::Others;

pub(crate) use archive::Music;
pub(crate) use archive::{exported, restore};

const INVALID: Error = Error::Failure("invalid_music_choice");

fn choice_of(row: &Row<'_>, at: usize) -> rusqlite::Result<Choice> {
    let kind: String = row.get(at)?;
    Ok(Choice {
        kind: Kind::of(&kind).unwrap_or(Kind::None),
        source: row.get(at + 1)?,
        item: row.get(at + 2)?,
        title: row.get(at + 3)?,
    })
}

fn chosen(db: &Connection, principal: &str, book: &str, edition: Option<&str>) -> Result<Chosen> {
    let whole = db
        .query_row_cached(
            "SELECT kind, source, item, title FROM reader_music WHERE principal_id=?1 AND edition_id=''
               AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY updated_at DESC, book_id LIMIT 1",
            [principal, book],
            |row| choice_of(row, 0),
        )
        .optional()?;
    let on = db
        .query_row_cached(
            "SELECT switched_on FROM reader_music_book WHERE principal_id=?1
               AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY updated_at DESC, book_id LIMIT 1",
            [principal, book],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false);
    let mut query = db.prepare_cached(
        "SELECT m.href, m.kind, m.source, m.item, m.title FROM reader_music m
         JOIN reading_resource r ON r.edition_id=m.edition_id AND r.href=m.href
         WHERE m.principal_id=?1 AND m.edition_id=?3
           AND (m.book_id=?2 OR m.book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
         ORDER BY r.rowid, m.updated_at DESC",
    )?;
    let rows = query.query_map(params![principal, book, edition.unwrap_or_default()], |row| {
        Ok((row.get(0)?, choice_of(row, 1)?))
    })?;
    let mut chapters: Vec<(String, Choice)> = rows.collect::<rusqlite::Result<_>>()?;
    chapters.dedup_by(|later, first| later.0 == first.0);
    Ok(Chosen {
        on,
        book: whole,
        chapters,
    })
}

fn replace(
    db: &Connection,
    principal: &str,
    book: &str,
    (edition, href): (&str, &str),
    choice: Option<&Choice>,
    now: i64,
) -> Result<()> {
    db.prepare_cached(
        "DELETE FROM reader_music WHERE principal_id=?1 AND edition_id=?3 AND href=?4
           AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
    )?
    .execute([principal, book, edition, href])?;
    if let Some(choice) = choice {
        db.prepare_cached(
            "INSERT INTO reader_music(principal_id, book_id, edition_id, href, kind, source, item, title, updated_at)
             VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )?
        .execute(params![
            principal,
            book,
            edition,
            href,
            choice.kind.name(),
            choice.source,
            choice.item,
            choice.title,
            now
        ])?;
    }
    Ok(())
}

fn in_book(db: &Connection, book: &str, edition: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reading_edition WHERE id=?2
           AND (series_id=?1 OR series_id IN (SELECT alias FROM work_alias WHERE work_id=?1)))",
        [book, edition],
        |row| row.get(0),
    )?)
}

fn choose(
    db: &Connection,
    principal: &str,
    book: &str,
    part: Part<'_>,
    choice: Option<&Choice>,
    now: i64,
) -> Result<()> {
    if choice.is_some_and(|choice| !choice.valid()) {
        return Err(INVALID);
    }
    let (edition, hrefs) = match part {
        Part::Book => return replace(db, principal, book, ("", ""), choice, now),
        Part::Chapters { edition, hrefs } => (edition, hrefs),
    };
    if hrefs.is_empty() || hrefs.len() > MOST_CHAPTERS || !in_book(db, book, edition)? {
        return Err(INVALID);
    }
    for href in hrefs {
        if crate::position::section_text(db, edition, href)?.is_none() {
            return Err(INVALID);
        }
        replace(db, principal, book, (edition, href), choice, now)?;
    }
    Ok(())
}

fn switch(db: &Connection, principal: &str, book: &str, on: bool, now: i64) -> Result<()> {
    db.execute(
        "DELETE FROM reader_music_book WHERE principal_id=?1
           AND book_id IN (SELECT alias FROM work_alias WHERE work_id=?2)",
        [principal, book],
    )?;
    db.execute(
        "INSERT INTO reader_music_book(principal_id, book_id, switched_on, updated_at) VALUES(?, ?, ?, ?)
         ON CONFLICT DO UPDATE SET switched_on=excluded.switched_on, updated_at=excluded.updated_at",
        params![principal, book, on, now],
    )?;
    Ok(())
}

pub(crate) fn carry(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    texts: &Texts,
    others: &mut Others<'_>,
) -> Result<()> {
    let rows: Vec<(String, String, String)> = db
        .prepare_cached(
            "SELECT book_id, edition_id, href FROM reader_music WHERE principal_id=?1 AND edition_id NOT IN ('', ?3)
               AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY updated_at DESC, edition_id, href",
        )?
        .query_map([principal, book, edition], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (kept_for, from, href) in rows {
        let Some(old) = others.section(&from, &href)? else {
            continue;
        };
        let start = edition_map::place(&old, texts, &href, 0).map(|(href, _)| href);
        let Some(here) = start.or_else(|| edition_map::section(&old, texts)) else {
            continue;
        };
        db.prepare_cached(
            "UPDATE reader_music SET book_id=?2, edition_id=?3, href=?4
             WHERE principal_id=?1 AND book_id=?5 AND edition_id=?6 AND href=?7 AND NOT EXISTS (
                SELECT 1 FROM reader_music WHERE principal_id=?1 AND book_id=?2 AND edition_id=?3 AND href=?4)",
        )?
        .execute([principal, book, edition, &here, &kept_for, &from, &href])?;
    }
    Ok(())
}
