use rusqlite::{Connection, params};
use wordperch_audiobooks_api::Asked;
use wordperch_reading_api::music::{Choice, Kind};
use wordperch_reading_api::recorded::{Music, Place, Recording, Restored};
use wordperch_store::Result;

use crate::shelf;

pub(crate) fn exported(db: &Connection, reader: &str) -> Result<Vec<Recording>> {
    let mut query = db.prepare_cached(
        "SELECT r.id,b.id,b.title,r.narrator,r.version FROM audiobook_recording r JOIN audiobook b ON b.id=r.audiobook_id
         WHERE r.id IN (SELECT recording_id FROM audiobook_place WHERE principal_id=?1
            UNION SELECT recording_id FROM audiobook_music WHERE principal_id=?1) ORDER BY b.title,b.id,r.id",
    )?;
    let kept = query
        .query_map([reader], |row| {
            let recording = Recording {
                book_id: String::new(),
                audiobook_id: row.get(1)?,
                title: row.get(2)?,
                narrator: row.get(3)?,
                version: row.get(4)?,
                place: None,
                music: Vec::new(),
            };
            Ok((row.get::<_, String>(0)?, recording))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut recordings = Vec::with_capacity(kept.len());
    for (id, mut recording) in kept {
        recording.place = shelf::place(db, reader, &id)?.map(|place| Place {
            part: place.part,
            at_ms: place.at_ms,
            saved_at: place.saved_at,
        });
        recording.music = music(db, reader, &id)?;
        recordings.push(recording);
    }
    Ok(recordings)
}

fn music(db: &Connection, reader: &str, recording: &str) -> Result<Vec<Music>> {
    let mut query = db.prepare_cached(
        "SELECT chapter,kind,source,item,title,updated_at FROM audiobook_music
         WHERE principal_id=? AND recording_id=? ORDER BY chapter",
    )?;
    let music = query.query_map([reader, recording], |row| {
        Ok(Music {
            chapter: u32::try_from(row.get::<_, i64>(0)?).ok(),
            kind: Kind::of(&row.get::<_, String>(1)?).unwrap_or(Kind::None),
            source: row.get(2)?,
            item: row.get(3)?,
            item_title: row.get(4)?,
            updated_at: row.get(5)?,
        })
    })?;
    Ok(music.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn restore(db: &Connection, asked: Asked<'_>, recordings: &[Recording], now: i64) -> Result<Restored> {
    let mut restored = Restored::default();
    for from in recordings {
        let Some(here) = shelf::like(db, asked, &from.version, &from.audiobook_id)? else {
            if !restored.missing.contains(&from.title) {
                restored.missing.push(from.title.clone());
            }
            continue;
        };
        let whose = (asked.reader, here.recording.as_str());
        if let Some(place) = &from.place {
            put_place(db, whose, place, now, &mut restored)?;
        }
        let same = here.version == from.version;
        for music in from.music.iter().filter(|music| same || music.chapter.is_none()) {
            put_music(db, whose, music, now, &mut restored)?;
        }
    }
    Ok(restored)
}

const fn counted(added: usize, count: &mut i32, already_here: &mut i32) {
    if added > 0 {
        *count += 1;
    } else {
        *already_here += 1;
    }
}

fn put_place(
    db: &Connection,
    (reader, recording): (&str, &str),
    place: &Place,
    now: i64,
    restored: &mut Restored,
) -> Result<()> {
    let Some(length) = shelf::length(db, recording, place.part)? else {
        return Ok(());
    };
    let added = db.execute(
        "INSERT OR IGNORE INTO audiobook_place(principal_id,recording_id,part,at_ms,revision,saved_at)
         VALUES(?1,?2,?3,?4,COALESCE((SELECT revision FROM audiobook_start WHERE principal_id=?1 AND recording_id=?2),1),?5)",
        params![
            reader,
            recording,
            place.part,
            place.at_ms.max(0).min(length.unwrap_or(i64::MAX)),
            place.saved_at.min(now)
        ],
    )?;
    counted(added, &mut restored.places, &mut restored.already_here);
    Ok(())
}

fn put_music(
    db: &Connection,
    (reader, recording): (&str, &str),
    music: &Music,
    now: i64,
    restored: &mut Restored,
) -> Result<()> {
    let choice = Choice {
        kind: music.kind,
        source: music.source.clone(),
        item: music.item.clone(),
        title: music.item_title.clone(),
    };
    if !choice.valid() {
        return Ok(());
    }
    if let Some(chapter) = music.chapter {
        let mut query = db.prepare_cached("SELECT 1 FROM audiobook_chapter WHERE recording_id=? AND chapter=?")?;
        if !query.exists(params![recording, chapter])? {
            return Ok(());
        }
    }
    let added = db.execute(
        "INSERT OR IGNORE INTO audiobook_music(principal_id,recording_id,chapter,kind,source,item,title,updated_at)
         VALUES(?,?,?,?,?,?,?,?)",
        params![
            reader,
            recording,
            music.chapter.map_or(-1, i64::from),
            choice.kind.name(),
            choice.source,
            choice.item,
            choice.title,
            music.updated_at.min(now)
        ],
    )?;
    counted(added, &mut restored.music, &mut restored.already_here);
    Ok(())
}
