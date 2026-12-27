use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_reading_api::printed::{Begins, Stretch};
use wordperch_store::{CachedReads as _, Result, Sqlite};

fn looked(db: &Connection, edition: &str, rule: i64) -> Result<Option<bool>> {
    Ok(db
        .query_row_cached(
            "SELECT found FROM reading_chapter_look WHERE edition_id=? AND rule=?",
            params![edition, rule],
            |r| r.get(0),
        )
        .optional()?)
}

fn keep(db: &Connection, edition: &str, rule: i64, chapters: Option<&[Stretch]>) -> Result<()> {
    let looked = db.execute(
        "INSERT INTO reading_chapter_look(edition_id, rule, found) SELECT id, ?2, ?3 FROM reading_edition WHERE id=?1
         ON CONFLICT(edition_id) DO UPDATE SET rule=excluded.rule, found=excluded.found",
        params![edition, rule, chapters.is_some()],
    )?;
    if looked == 0 {
        return Ok(());
    }
    db.execute("DELETE FROM reading_chapter WHERE edition_id=?", [edition])?;
    let mut insert = db.prepare_cached(
        "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
         VALUES(?,?,?,?,?,?,?,?,?)",
    )?;
    for one in chapters.unwrap_or_default() {
        insert.execute(params![
            edition, one.href, one.offset, one.ends, one.number, one.title, one.starts, one.listed, one.words
        ])?;
    }
    Ok(())
}

fn wanted_without(db: &Connection, rule: i64) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT w.edition_id FROM (
                SELECT edition_id, 0 AS later, updated_at AS at FROM reader_note
                UNION ALL SELECT edition_id, 1, saved_at FROM reading_checkpoint) w
             JOIN reading_edition e ON e.id=w.edition_id
             WHERE NOT EXISTS (SELECT 1 FROM reading_chapter_look l WHERE l.edition_id=w.edition_id AND l.rule=?)
             ORDER BY w.later, w.at DESC LIMIT 1",
            [rule],
            |r| r.get(0),
        )
        .optional()?)
}

fn chapters(db: &Connection, edition: &str) -> Result<Vec<Begins>> {
    let mut select = db.prepare_cached(
        "SELECT c.href, c.utf16_offset, c.number FROM reading_chapter c
         JOIN reading_resource r ON r.edition_id=c.edition_id AND r.href=c.href
         WHERE c.edition_id=? ORDER BY r.rowid, c.utf16_offset",
    )?;
    let begins = select.query_map([edition], |r| {
        Ok(Begins {
            href: r.get(0)?,
            offset: r.get(1)?,
            number: r.get(2)?,
        })
    })?;
    Ok(begins.collect::<rusqlite::Result<_>>()?)
}

fn stretches(db: &Connection, editions: &[String]) -> Result<HashMap<String, Vec<Stretch>>> {
    let mut select = db.prepare_cached(
        "SELECT c.edition_id, c.href, c.utf16_offset, c.ends, c.number, c.title, c.starts, c.listed, c.words
         FROM json_each(?) asked JOIN reading_chapter c ON c.edition_id=asked.value
         JOIN reading_resource r ON r.edition_id=c.edition_id AND r.href=c.href
         ORDER BY r.rowid, c.utf16_offset",
    )?;
    let asked = serde_json::Value::from(editions.to_vec()).to_string();
    let rows = select.query_map([asked], |r| {
        Ok((
            r.get(0)?,
            Stretch {
                href: r.get(1)?,
                offset: r.get(2)?,
                ends: r.get(3)?,
                number: r.get(4)?,
                title: r.get(5)?,
                starts: r.get(6)?,
                listed: r.get(7)?,
                words: r.get(8)?,
            },
        ))
    })?;
    let mut found: HashMap<String, Vec<Stretch>> = HashMap::new();
    for row in rows {
        let (edition, stretch): (String, Stretch) = row?;
        found.entry(edition).or_default().push(stretch);
    }
    Ok(found)
}

pub(crate) fn only_named(db: &Connection, edition: &str) -> Result<bool> {
    let chapters = chapters(db, edition)?;
    Ok(!chapters.is_empty() && chapters.iter().all(|one| one.number.is_none()))
}

pub(crate) fn reached(db: &Connection, edition: &str, (href, offset): (&str, i32)) -> Result<Option<i32>> {
    let chapters = chapters(db, edition)?;
    if chapters.iter().all(|one| one.number.is_none()) {
        return Ok(None);
    }
    let here = chapters
        .iter()
        .rposition(|one| one.href == href && one.offset <= offset);
    let begun = here.and_then(|here| chapters.get(..=here)).unwrap_or_default();
    Ok(Some(begun.iter().rev().find_map(|one| one.number).unwrap_or(0)))
}

pub(crate) fn chapter_at(db: &Connection, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<i32>> {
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

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::printed::Printed<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn looked(db: &Connection, edition: &str, rule: i64) -> Result<Option<bool>> {
        looked(db, edition, rule)
    }

    #[inline]
    fn keep(db: &Connection, edition: &str, rule: i64, chapters: Option<&[Stretch]>) -> Result<()> {
        keep(db, edition, rule, chapters)
    }

    #[inline]
    fn wanted_without(db: &Connection, rule: i64) -> Result<Option<String>> {
        wanted_without(db, rule)
    }

    #[inline]
    fn chapters(db: &Connection, edition: &str) -> Result<Vec<Begins>> {
        chapters(db, edition)
    }

    #[inline]
    fn stretches(db: &Connection, editions: &[String]) -> Result<HashMap<String, Vec<Stretch>>> {
        stretches(db, editions)
    }

    #[inline]
    fn chapter_at(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<Option<i32>> {
        Ok(chapter_at(db, edition, href, offset)?)
    }

    #[inline]
    fn chapter_name(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<Option<String>> {
        Ok(crate::called::Called::new(db).at(edition, href, offset)?)
    }

    #[inline]
    fn chapter_names(db: &Connection, edition: &str, href: &str) -> Result<Vec<String>> {
        Ok(crate::called::Called::new(db).within(edition, href)?)
    }
}
