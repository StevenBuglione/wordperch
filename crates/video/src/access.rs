use rusqlite::{Connection, Transaction, params};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{Admitted, Section};

pub(crate) fn viewers(db: &Connection, source: &str) -> Result<Vec<String>> {
    let mut query =
        db.prepare_cached("SELECT DISTINCT principal_id FROM video_access WHERE source=? ORDER BY principal_id")?;
    let rows = query.query_map([source], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn allow(tx: &Transaction<'_>, source: &str, readers: &[String], now: i64) -> Result<()> {
    for reader in viewers(tx, source)? {
        if !readers.contains(&reader) {
            tx.execute(
                "DELETE FROM video_access WHERE principal_id=? AND source=?",
                [&reader, source],
            )?;
        }
    }
    tx.execute("DELETE FROM video_access WHERE source=? AND section<>''", [source])?;
    readers.iter().try_for_each(|reader| give(tx, reader, source, "", now))
}

fn give(tx: &Transaction<'_>, reader: &str, source: &str, section: &str, now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO video_access(principal_id, source, section, given_at)
         SELECT r.id, s.source, ?3, ?4 FROM library_reader r, video_sources s WHERE r.id=?1 AND s.source=?2
         ON CONFLICT DO NOTHING",
        params![reader, source, section, now],
    )?;
    Ok(())
}

fn having(db: &Connection, source: &str, section: &str) -> Result<Vec<String>> {
    let mut query = db.prepare_cached(
        "SELECT DISTINCT principal_id FROM video_access WHERE source=?1 AND section IN ('', ?2) ORDER BY principal_id",
    )?;
    let rows = query.query_map([source, section], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn admitted(db: &Connection, source: &str) -> Result<Vec<Admitted>> {
    let mut query =
        db.prepare_cached("SELECT section, name FROM video_sections WHERE source=? ORDER BY name, section")?;
    let rows = query.query_map([source], |row| {
        Ok(Section {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    let mut out = Vec::new();
    for section in rows {
        let section = section?;
        let readers = having(db, source, &section.id)?;
        out.push(Admitted { section, readers });
    }
    Ok(out)
}

pub(crate) fn admit(tx: &Transaction<'_>, source: &str, section: &str, readers: &[String], now: i64) -> Result<bool> {
    let sections = admitted(tx, source)?;
    if sections.iter().all(|one| one.section.id != section) {
        return Ok(false);
    }
    for reader in having(tx, source, section)?
        .iter()
        .filter(|reader| !readers.contains(*reader))
    {
        let everywhere: bool = tx.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM video_access WHERE principal_id=? AND source=? AND section='')",
            [reader, source],
            |row| row.get(0),
        )?;
        if everywhere {
            for other in sections.iter().filter(|one| one.section.id != section) {
                give(tx, reader, source, &other.section.id, now)?;
            }
        }
        tx.execute(
            "DELETE FROM video_access WHERE principal_id=? AND source=? AND section IN ('', ?)",
            [reader, source, section],
        )?;
    }
    let had = having(tx, source, section)?;
    let new = readers.iter().filter(|reader| !had.contains(*reader));
    new.into_iter()
        .try_for_each(|reader| give(tx, reader, source, section, now))?;
    Ok(true)
}
