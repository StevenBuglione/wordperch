use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{Identity, Kind};

use crate::works;

struct Part {
    item: String,
    title: String,
    number: Option<u32>,
    parent: String,
    held: Option<String>,
}

fn out_of_place(db: &Connection, source: &str, kind: Kind) -> Result<Vec<Part>> {
    let mut query = db.prepare_cached(
        "SELECT i.item, i.title, i.number, p.work, w.id FROM video_items i
         JOIN screen_copies p ON p.source=i.source AND p.item=i.parent
         LEFT JOIN screen_copies c ON c.source=i.source AND c.item=i.item
         LEFT JOIN screen_works w ON w.id=c.work AND w.kind=i.kind
         WHERE i.source=?1 AND i.kind=?2
             AND (w.id IS NULL OR w.parent IS NOT p.work OR w.number IS NOT i.number OR w.title<>i.title)
         ORDER BY i.item",
    )?;
    let rows = query.query_map([source, kind.name()], |row| {
        Ok(Part {
            item: row.get(0)?,
            title: row.get(1)?,
            number: row.get(2)?,
            parent: row.get(3)?,
            held: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn there(db: &Connection, kind: Kind, part: &Part) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT id FROM screen_works WHERE parent=?1 AND kind=?2 AND number IS ?3 AND (?3 IS NOT NULL OR title=?4)
             ORDER BY added_at, id LIMIT 1",
            params![part.parent, kind.name(), part.number, part.title],
            |row| row.get(0),
        )
        .optional()?)
}

fn alone(db: &Connection, source: &str, part: &Part, work: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT NOT EXISTS(SELECT 1 FROM screen_copies WHERE work=?1 AND NOT (source=?2 AND item=?3))",
        [work, source, &part.item],
        |row| row.get(0),
    )?)
}

fn place(tx: &Transaction<'_>, source: &str, kind: Kind, part: &Part, now: i64) -> Result<()> {
    let named = Identity {
        kind,
        title: part.title.clone(),
        year: None,
        identifiers: Vec::new(),
    };
    let held = match &part.held {
        Some(work) if alone(tx, source, part, work)? => Some(work.clone()),
        Some(_) | None => None,
    };
    let work = match there(tx, kind, part)?.or(held) {
        Some(work) => work,
        None => works::create(tx, &named, now)?,
    };
    works::rename(tx, &work, &named)?;
    tx.execute(
        "UPDATE screen_works SET parent=?2, number=?3 WHERE id=?1",
        params![work, part.parent, part.number],
    )?;
    tx.execute(
        "INSERT INTO screen_copies(source, item, work) VALUES (?, ?, ?)
         ON CONFLICT(source, item) DO UPDATE SET work=excluded.work",
        [source, &part.item, &work],
    )?;
    Ok(())
}

pub(crate) fn arrange(tx: &Transaction<'_>, source: &str, now: i64) -> Result<()> {
    for kind in [Kind::Season, Kind::Episode] {
        for part in out_of_place(tx, source, kind)? {
            place(tx, source, kind, &part, now)?;
        }
        tx.execute(
            "DELETE FROM screen_copies AS c WHERE c.source=?1 AND EXISTS(SELECT 1 FROM video_items i
                 WHERE i.source=c.source AND i.item=c.item AND i.kind=?2 AND NOT EXISTS(
                     SELECT 1 FROM screen_copies p WHERE p.source=i.source AND p.item=i.parent))",
            [source, kind.name()],
        )?;
    }
    Ok(())
}
