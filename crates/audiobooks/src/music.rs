use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_audiobooks_api::{Asked, NewMusic};
use wordperch_reading_api::music::{Choice, Chosen, Kind};
use wordperch_store::{Error, Result};

use crate::shelf;

const WHOLE: i64 = -1;
const CHAPTER: &str = "heard:";
const INVALID: Error = Error::Failure("invalid_music_choice");

fn choice(row: &Row<'_>) -> rusqlite::Result<(i64, Choice)> {
    let kind: String = row.get(1)?;
    let choice = Choice {
        kind: Kind::of(&kind).unwrap_or(Kind::None),
        source: row.get(2)?,
        item: row.get(3)?,
        title: row.get(4)?,
    };
    Ok((row.get(0)?, choice))
}

fn kept(db: &Connection, reader: &str, recording: &str) -> Result<Chosen> {
    let on = db
        .prepare_cached("SELECT switched_on FROM audiobook_music_on WHERE principal_id=? AND recording_id=?")?
        .query_row([reader, recording], |row| row.get(0))
        .optional()?
        .unwrap_or(false);
    let mut chosen = Chosen {
        on,
        ..Chosen::default()
    };
    let mut query = db.prepare_cached(
        "SELECT m.chapter,m.kind,m.source,m.item,m.title FROM audiobook_music m
         WHERE m.principal_id=?1 AND m.recording_id=?2 AND (m.chapter=-1 OR EXISTS(
            SELECT 1 FROM audiobook_chapter c WHERE c.recording_id=?2 AND c.chapter=m.chapter)) ORDER BY m.chapter",
    )?;
    for row in query.query_map([reader, recording], choice)? {
        match row? {
            (WHOLE, whole) => chosen.book = Some(whole),
            (chapter, own) => chosen.chapters.push((format!("{CHAPTER}{chapter}"), own)),
        }
    }
    Ok(chosen)
}

pub(crate) fn chosen(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Chosen>> {
    let Some(playing) = shelf::playing(db, asked, id)? else {
        return Ok(None);
    };
    kept(db, asked.reader, &playing.recording).map(Some)
}

fn chapter(db: &Connection, recording: &str, href: &str) -> Result<i64> {
    let number: u32 = href
        .strip_prefix(CHAPTER)
        .and_then(|number| number.parse().ok())
        .ok_or(INVALID)?;
    db.prepare_cached("SELECT chapter FROM audiobook_chapter WHERE recording_id=? AND chapter=?")?
        .query_row(params![recording, number], |row| row.get(0))
        .optional()?
        .ok_or(INVALID)
}

fn replace(
    db: &Connection,
    (reader, recording): (&str, &str),
    chapter: i64,
    choice: Option<&Choice>,
    now: i64,
) -> Result<()> {
    let Some(choice) = choice else {
        db.execute(
            "DELETE FROM audiobook_music WHERE principal_id=? AND recording_id=? AND chapter=?",
            params![reader, recording, chapter],
        )?;
        return Ok(());
    };
    db.execute(
        "INSERT INTO audiobook_music(principal_id,recording_id,chapter,kind,source,item,title,updated_at)
         VALUES(?,?,?,?,?,?,?,?) ON CONFLICT DO UPDATE SET kind=excluded.kind,source=excluded.source,
            item=excluded.item,title=excluded.title,updated_at=excluded.updated_at",
        params![
            reader,
            recording,
            chapter,
            choice.kind.name(),
            choice.source,
            choice.item,
            choice.title,
            now
        ],
    )?;
    Ok(())
}

pub(crate) fn choose(
    db: &Connection,
    asked: Asked<'_>,
    id: &str,
    new: NewMusic<'_>,
    now: i64,
) -> Result<Option<Chosen>> {
    let Some(playing) = shelf::playing(db, asked, id)? else {
        return Ok(None);
    };
    let whose = (asked.reader, playing.recording.as_str());
    if let Some(choice) = new.choice {
        if choice.is_some_and(|choice| !choice.valid()) || new.chapters.is_some_and(<[String]>::is_empty) {
            return Err(INVALID);
        }
        match new.chapters {
            None => replace(db, whose, WHOLE, choice, now)?,
            Some(hrefs) => {
                for href in hrefs {
                    replace(db, whose, chapter(db, whose.1, href)?, choice, now)?;
                }
            }
        }
    }
    if let Some(on) = new.on {
        db.execute(
            "INSERT INTO audiobook_music_on(principal_id,recording_id,switched_on,updated_at) VALUES(?,?,?,?)
             ON CONFLICT DO UPDATE SET switched_on=excluded.switched_on,updated_at=excluded.updated_at",
            params![whose.0, whose.1, on, now],
        )?;
    }
    kept(db, whose.0, whose.1).map(Some)
}
