use rusqlite::{Connection, Row, Transaction, params};
use serde_json::{Value, json};
use wordperch_store::Result;
use wordperch_video_api::{Contents, File, FilePlace, Mark};

pub(crate) const CONTENTS: &str = "t.duration_ms, t.picture, COALESCE(t.width, 0), COALESCE(t.height, 0),
    COALESCE(t.sounds, '[]'), COALESCE(t.marks, '[]')";

pub(crate) fn millis(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<u64>> {
    Ok(row
        .get::<_, Option<i64>>(at)?
        .and_then(|value| u64::try_from(value).ok()))
}

pub(crate) fn whole(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn list(text: &str) -> Vec<Value> {
    serde_json::from_str(text).unwrap_or_default()
}

pub(crate) fn contents(row: &Row<'_>, from: usize) -> rusqlite::Result<Contents> {
    let sounds: String = row.get(from + 4)?;
    let marks: String = row.get(from + 5)?;
    let mark = |value: &Value| {
        Some(Mark {
            start_ms: value.get("startMs")?.as_u64()?,
            title: value.get("title").and_then(Value::as_str).map(str::to_owned),
        })
    };
    Ok(Contents {
        duration_ms: millis(row, from)?,
        picture: row.get(from + 1)?,
        width: row.get(from + 2)?,
        height: row.get(from + 3)?,
        sounds: list(&sounds)
            .iter()
            .filter_map(|one| one.as_str().map(str::to_owned))
            .collect(),
        marks: list(&marks).iter().filter_map(mark).collect(),
    })
}

pub(crate) fn file(row: &Row<'_>, from: usize) -> rusqlite::Result<File> {
    Ok(File {
        version: row.get(from)?,
        place: FilePlace {
            folder: row.get(from + 1)?,
            path: row.get(from + 2)?,
            stamp: row.get(from + 3)?,
        },
    })
}

pub(crate) fn unread(db: &Connection, source: &str, most: u32) -> Result<Vec<(String, File)>> {
    let mut query = db.prepare_cached(
        "SELECT v.item, v.version, v.folder, v.path, v.stamp FROM video_versions v
         JOIN video_items i ON i.source=v.source AND i.item=v.item
         WHERE v.source=?1 AND i.kind IN ('FILM', 'EPISODE') AND NOT EXISTS(SELECT 1 FROM video_contents t
             WHERE t.source=v.source AND t.item=v.item AND t.version=v.version)
         ORDER BY v.item, v.version LIMIT ?2",
    )?;
    let rows = query.query_map(params![source, most], |row| Ok((row.get(0)?, file(row, 1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn read(tx: &Transaction<'_>, source: &str, item: &str, file: &File, found: &Contents) -> Result<()> {
    let marks = found
        .marks
        .iter()
        .map(|mark| json!({"startMs": mark.start_ms, "title": mark.title}));
    tx.execute(
        "INSERT INTO video_contents(source, item, version, duration_ms, picture, width, height, sounds, marks)
         SELECT source, item, version, ?5, ?6, ?7, ?8, ?9, ?10 FROM video_versions
         WHERE source=?1 AND item=?2 AND version=?3 AND stamp=?4 ON CONFLICT DO NOTHING",
        params![
            source,
            item,
            file.version,
            file.place.stamp,
            found.duration_ms.map(whole),
            found.picture,
            found.width,
            found.height,
            json!(found.sounds).to_string(),
            marks.collect::<Value>().to_string(),
        ],
    )?;
    Ok(())
}
