use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_reading_api::printed::Begins;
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

fn keep(db: &Connection, edition: &str, rule: i64, chapters: Option<&[Begins]>) -> Result<()> {
    let looked = db.execute(
        "INSERT INTO reading_chapter_look(edition_id, rule, found) SELECT id, ?2, ?3 FROM reading_edition WHERE id=?1
         ON CONFLICT(edition_id) DO UPDATE SET rule=excluded.rule, found=excluded.found",
        params![edition, rule, chapters.is_some()],
    )?;
    if looked == 0 {
        return Ok(());
    }
    db.execute("DELETE FROM reading_chapter WHERE edition_id=?", [edition])?;
    let mut insert = db.prepare_cached("INSERT INTO reading_chapter VALUES(?,?,?,?)")?;
    for begins in chapters.unwrap_or_default() {
        insert.execute(params![edition, begins.href, begins.offset, begins.number])?;
    }
    Ok(())
}

fn noted_without(db: &Connection, rule: i64) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT n.edition_id FROM reader_note n JOIN reading_edition e ON e.id=n.edition_id
             WHERE NOT EXISTS (SELECT 1 FROM reading_chapter_look l WHERE l.edition_id=n.edition_id AND l.rule=?)
             ORDER BY n.updated_at DESC LIMIT 1",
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
    fn keep(db: &Connection, edition: &str, rule: i64, chapters: Option<&[Begins]>) -> Result<()> {
        keep(db, edition, rule, chapters)
    }

    #[inline]
    fn noted_without(db: &Connection, rule: i64) -> Result<Option<String>> {
        noted_without(db, rule)
    }

    #[inline]
    fn chapters(db: &Connection, edition: &str) -> Result<Vec<Begins>> {
        chapters(db, edition)
    }

    #[inline]
    fn chapter_at(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<Option<i32>> {
        Ok(chapter_at(db, edition, href, offset)?)
    }
}
