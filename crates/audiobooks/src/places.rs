use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_audiobooks_api::{Asked, Guard, NewPlace, Place, Saved};
use wordperch_core::reading::checkpoint::device_label;
use wordperch_store::Result;

use crate::shelf;

const RECEIPTS: i32 = 64;

pub(crate) struct Held {
    path: String,
    mark: String,
}

pub(crate) fn parts(db: &Connection, recording: &str) -> Result<Vec<Held>> {
    let mut query = db.prepare_cached("SELECT path,mark FROM audiobook_part WHERE recording_id=? ORDER BY part")?;
    let parts = query.query_map([recording], |r| {
        Ok(Held {
            path: r.get(0)?,
            mark: r.get(1)?,
        })
    })?;
    Ok(parts.collect::<rusqlite::Result<_>>()?)
}

fn moved(old: &[Held], new: &[Held], part: usize) -> Option<usize> {
    let was = old.get(part)?;
    let by_path = new.iter().position(|held| held.path == was.path);
    by_path.or_else(|| new.iter().position(|held| held.mark == was.mark))
}

pub(crate) fn carry(db: &Connection, recording: &str, old: &[Held]) -> Result<()> {
    let new = parts(db, recording)?;
    if new.is_empty() {
        return Ok(());
    }
    let mut query = db.prepare_cached("SELECT principal_id,part FROM audiobook_place WHERE recording_id=?")?;
    let places = query
        .query_map([recording], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (reader, part) in places {
        let was = usize::try_from(part).unwrap_or(usize::MAX);
        let there = moved(old, &new, was);
        if there == Some(was) {
            continue;
        }
        let part = there.unwrap_or_else(|| was.min(new.len() - 1));
        db.execute(
            "UPDATE audiobook_place SET part=?1,at_ms=CASE WHEN ?2 THEN at_ms ELSE 0 END,revision=revision+1
             WHERE principal_id=?3 AND recording_id=?4",
            params![
                u32::try_from(part).unwrap_or_default(),
                there.is_some(),
                reader,
                recording
            ],
        )?;
    }
    Ok(())
}

pub(crate) fn shown(row: &rusqlite::Row<'_>, from: usize) -> rusqlite::Result<Option<Place>> {
    let Some(part) = row.get(from)? else {
        return Ok(None);
    };
    Ok(Some(Place {
        part,
        at_ms: row.get(from + 1)?,
        heard_ms: row.get(from + 2)?,
        revision: row.get(from + 3)?,
        saved_at: row.get(from + 4)?,
        saved_by: row.get(from + 5)?,
    }))
}

enum Repeat {
    New,
    Same,
    Other,
}

fn repeat(db: &Connection, reader: &str, recording: &str, at: (u32, i64), guard: Guard<'_>) -> Result<Repeat> {
    let Guard::Revision { expected, operation } = guard else {
        return Ok(Repeat::New);
    };
    let mut query = db.prepare_cached(
        "SELECT recording_id=? AND part=? AND at_ms=? AND expected_revision=? FROM audiobook_place_receipt
         WHERE principal_id=? AND operation_id=?",
    )?;
    let same: Option<bool> = query
        .query_row(params![recording, at.0, at.1, expected, reader, operation], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(match same {
        None => Repeat::New,
        Some(true) => Repeat::Same,
        Some(false) => Repeat::Other,
    })
}

fn outdated(guard: Guard<'_>, current: Option<&Place>) -> bool {
    let revision = current.map(|place| place.revision);
    match guard {
        Guard::Revision { expected, .. } => revision.unwrap_or(0) != expected,
        Guard::Shown { expected } => match (expected, revision) {
            (Some(expected), Some(revision)) => expected != revision,
            (None, _) | (_, None) => false,
        },
    }
}

const PLACES: [&str; 2] = ["audiobook_place_receipt", "audiobook_place"];
const MUSIC: [&str; 2] = ["audiobook_music", "audiobook_music_on"];

pub(crate) fn start_over(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<()> {
    for audiobook in audiobooks {
        db.execute(
            "INSERT INTO audiobook_start(principal_id,recording_id,revision,at)
             SELECT ?1,r.id,MIN(MAX(COALESCE(p.revision,0),COALESCE(s.revision,0)),2147483646)+1,
                CAST(strftime('%s','now') AS INTEGER)
             FROM audiobook_recording r
             LEFT JOIN audiobook_place p ON p.recording_id=r.id AND p.principal_id=?1
             LEFT JOIN audiobook_start s ON s.recording_id=r.id AND s.principal_id=?1
             WHERE r.audiobook_id=?2
             ON CONFLICT(principal_id,recording_id) DO UPDATE SET revision=excluded.revision,at=excluded.at",
            [reader, audiobook],
        )?;
    }
    erase(db, &PLACES, reader, audiobooks)
}

pub(crate) fn began(db: &Connection, reader: &str, recording: &str) -> Result<i32> {
    let mut query =
        db.prepare_cached("SELECT revision FROM audiobook_start WHERE principal_id=? AND recording_id=?")?;
    Ok(query
        .query_row([reader, recording], |r| r.get(0))
        .optional()?
        .unwrap_or(0))
}

pub(crate) fn began_in(db: &Connection, asked: Asked<'_>, id: &str) -> Result<i32> {
    match shelf::playing(db, asked, id)? {
        Some(playing) => began(db, asked.reader, &playing.recording),
        None => Ok(0),
    }
}

pub(crate) fn begun_at(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<Option<i64>> {
    let mut query = db.prepare_cached(
        "SELECT MAX(s.at) FROM audiobook_start s JOIN audiobook_recording r ON r.id=s.recording_id
         WHERE s.principal_id=? AND r.audiobook_id=?",
    )?;
    let mut latest = None;
    for audiobook in audiobooks {
        latest = latest.max(query.query_row([reader, audiobook], |r| r.get(0))?);
    }
    Ok(latest)
}

fn starts_again(db: &Connection, recording: &str, current: Option<&Place>, beginning: bool) -> rusqlite::Result<bool> {
    let Some(place) = current.filter(|_| beginning) else {
        return Ok(false);
    };
    let mut query = db.prepare_cached(
        "SELECT NOT EXISTS(SELECT 1 FROM audiobook_part WHERE recording_id=?1
            AND (part>?2 OR part=?2 AND (length_ms IS NULL OR length_ms>?3)))",
    )?;
    query.query_row(params![recording, place.part, place.at_ms], |r| r.get(0))
}

pub(crate) fn forget(db: &Connection, reader: &str, audiobooks: &[String]) -> rusqlite::Result<()> {
    erase(db, &PLACES, reader, audiobooks)?;
    erase(db, &["audiobook_start"], reader, audiobooks)?;
    erase(db, &MUSIC, reader, audiobooks)
}

fn erase(db: &Connection, tables: &[&str], reader: &str, audiobooks: &[String]) -> rusqlite::Result<()> {
    for audiobook in audiobooks {
        for table in tables {
            db.execute(
                &format!(
                    "DELETE FROM {table} WHERE principal_id=?
                     AND recording_id IN (SELECT id FROM audiobook_recording WHERE audiobook_id=?)"
                ),
                [reader, audiobook],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn save(db: &Connection, asked: Asked<'_>, id: &str, new: NewPlace<'_>, now: i64) -> Result<Saved> {
    let Some(playing) = shelf::playing(db, asked, id)? else {
        return Ok(Saved::NotFound);
    };
    if playing.version != new.version {
        return Ok(Saved::OtherParts);
    }
    let Some(part) = shelf::length(db, &playing.recording, new.part)? else {
        return Ok(Saved::OtherParts);
    };
    let at = new.at_ms.clamp(0, part.unwrap_or(i64::MAX));
    let recording = playing.recording.as_str();
    let current = shelf::place(db, asked.reader, recording)?;
    match repeat(db, asked.reader, recording, (new.part, at), new.guard)? {
        Repeat::New => {}
        Repeat::Same => return Ok(current.map_or(Saved::Stale(None), Saved::Saved)),
        Repeat::Other => return Ok(Saved::Reused),
    }
    let began = began(db, asked.reader, recording)?;
    let removed = began > 0 && current.is_none() && new.guard.stood();
    if removed || new.reading.is_over(began) || outdated(new.guard, current.as_ref()) {
        return Ok(Saved::Stale(current));
    }
    let beginning = new.part == 0 && at == 0;
    let begins = new.reading.begins || starts_again(db, recording, current.as_ref(), beginning)?;
    let Some(revision) = current.map_or(Some(began.max(1)), |place| place.revision.checked_add(1)) else {
        return Ok(Saved::Reused);
    };
    if begins {
        db.execute(
            "INSERT INTO audiobook_start(principal_id,recording_id,revision,at) VALUES(?,?,?,?)
             ON CONFLICT(principal_id,recording_id) DO UPDATE SET revision=excluded.revision,at=excluded.at",
            params![asked.reader, recording, revision, now],
        )?;
    }
    db.execute(
        "INSERT INTO audiobook_place(principal_id,recording_id,part,at_ms,revision,saved_at,saved_by)
         VALUES(?,?,?,?,?,?,?) ON CONFLICT(principal_id,recording_id) DO UPDATE SET part=excluded.part,
            at_ms=excluded.at_ms,revision=excluded.revision,saved_at=excluded.saved_at,saved_by=excluded.saved_by",
        params![
            asked.reader,
            recording,
            new.part,
            at,
            revision,
            now,
            device_label(new.device)
        ],
    )?;
    if let Guard::Revision { expected, operation } = new.guard {
        db.execute(
            "INSERT INTO audiobook_place_receipt(principal_id,operation_id,recording_id,part,at_ms,expected_revision,revision)
             VALUES(?,?,?,?,?,?,?)",
            params![asked.reader, operation, recording, new.part, at, expected, revision],
        )?;
        db.execute(
            "DELETE FROM audiobook_place_receipt WHERE recording_id=? AND principal_id=? AND revision<=?",
            params![recording, asked.reader, revision.saturating_sub(RECEIPTS)],
        )?;
    }
    Ok(shelf::place(db, asked.reader, recording)?.map_or(Saved::Stale(None), Saved::Saved))
}

pub(crate) fn forget_library(db: &Connection, library: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM audiobook WHERE connection_id=?", [library])?;
    Ok(())
}
