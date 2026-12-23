use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_music_api::{HELD_FOR, Place};
use wordperch_store::{CachedReads as _, Result};

pub(crate) fn allowed(db: &Connection, reader: &str, source: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM music_access WHERE principal_id=? AND source=?)",
        [reader, source],
        |row| row.get(0),
    )?)
}

pub(crate) fn listeners(db: &Connection, source: &str) -> Result<Vec<String>> {
    let mut query = db.prepare_cached("SELECT principal_id FROM music_access WHERE source=? ORDER BY principal_id")?;
    let rows = query.query_map([source], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn allow(tx: &Transaction<'_>, source: &str, readers: &[String], now: i64) -> Result<()> {
    for reader in listeners(tx, source)? {
        if !readers.contains(&reader) {
            tx.execute(
                "DELETE FROM music_access WHERE principal_id=? AND source=?",
                [&reader, source],
            )?;
            leave(tx, &reader, source)?;
        }
    }
    for reader in readers {
        tx.execute(
            "INSERT INTO music_access(principal_id, source, given_at)
             SELECT id, ?2, ?3 FROM library_reader WHERE id=?1 ON CONFLICT DO NOTHING",
            params![reader, source, now],
        )?;
    }
    Ok(())
}

pub(crate) fn chosen(db: &Connection, reader: &str, source: &str) -> Result<Option<Place>> {
    Ok(db
        .query_row_cached(
            "SELECT destination, name, lost_at IS NOT NULL FROM music_destination WHERE principal_id=? AND source=?",
            [reader, source],
            |row| {
                Ok(Place {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    lost: row.get(2)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn taken(db: &Connection, reader: &str, source: &str, now: i64) -> Result<Vec<String>> {
    let mut query = db.prepare_cached(
        "SELECT destination FROM music_destination
         WHERE source=? AND principal_id<>? AND lost_at IS NULL AND used_at>=? ORDER BY destination",
    )?;
    let rows = query.query_map(params![source, reader, now - HELD_FOR], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn choose(tx: &Transaction<'_>, reader: &str, source: &str, place: &Place, now: i64) -> Result<bool> {
    if taken(tx, reader, source, now)?.contains(&place.id) {
        return Ok(false);
    }
    tx.execute(
        "DELETE FROM music_destination WHERE source=? AND (principal_id=? OR destination=?)",
        [source, reader, &place.id],
    )?;
    tx.execute(
        "INSERT INTO music_destination(principal_id, source, destination, name, chosen_at, used_at, lost_at)
         VALUES(?, ?, ?, ?, ?5, ?5, NULL)",
        params![reader, source, place.id, place.name, now],
    )?;
    Ok(true)
}

pub(crate) fn used(tx: &Transaction<'_>, reader: &str, source: &str, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE music_destination SET used_at=?1, lost_at=NULL
         WHERE principal_id=?2 AND source=?3 AND (lost_at IS NOT NULL OR used_at<?1-600)",
        params![now, reader, source],
    )?;
    Ok(())
}

pub(crate) fn lost(tx: &Transaction<'_>, reader: &str, source: &str, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE music_destination SET lost_at=coalesce(lost_at, ?) WHERE principal_id=? AND source=?",
        params![now, reader, source],
    )?;
    Ok(())
}

pub(crate) fn leave(tx: &Transaction<'_>, reader: &str, source: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM music_destination WHERE principal_id=? AND source=?",
        [reader, source],
    )?;
    Ok(())
}
