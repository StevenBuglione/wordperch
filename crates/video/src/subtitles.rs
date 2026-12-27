use rusqlite::{Connection, Transaction, params};
use wordperch_store::Result;
use wordperch_video_api::{FilePlace, Subtitles};

pub(crate) fn of(db: &Connection, source: &str, item: &str, version: &str) -> Result<Vec<Subtitles>> {
    let mut query = db.prepare_cached(
        "SELECT version, folder, path, stamp, language, name, forced, sounds FROM video_subtitles
         WHERE source=? AND item=? AND version=? ORDER BY place",
    )?;
    let rows = query.query_map([source, item, version], |row| {
        Ok(Subtitles {
            version: row.get(0)?,
            place: FilePlace {
                folder: row.get(1)?,
                path: row.get(2)?,
                stamp: row.get(3)?,
            },
            language: row.get(4)?,
            name: row.get(5)?,
            forced: row.get(6)?,
            sounds: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn keep(tx: &Transaction<'_>, source: &str, item: &str, found: &[Subtitles]) -> Result<()> {
    let mut insert = tx.prepare_cached(
        "INSERT INTO video_subtitles(source, item, version, place, folder, path, stamp, language, name, forced, sounds)
         SELECT source, item, version, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11 FROM video_versions
         WHERE source=?1 AND item=?2 AND version=?3",
    )?;
    for (at, one) in (0_i64..).zip(found) {
        insert.execute(params![
            source,
            item,
            one.version,
            at,
            one.place.folder,
            one.place.path,
            one.place.stamp,
            one.language,
            one.name,
            one.forced,
            one.sounds,
        ])?;
    }
    Ok(())
}
