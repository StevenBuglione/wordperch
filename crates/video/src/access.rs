use rusqlite::{Connection, Transaction, params};
use wordperch_store::Result;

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
    for reader in readers {
        tx.execute(
            "INSERT INTO video_access(principal_id, source, section, given_at)
             SELECT r.id, s.source, '', ?3 FROM library_reader r, video_sources s WHERE r.id=?1 AND s.source=?2
             ON CONFLICT DO NOTHING",
            params![reader, source, now],
        )?;
    }
    Ok(())
}
