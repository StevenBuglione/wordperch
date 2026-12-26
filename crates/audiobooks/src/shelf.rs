use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_audiobooks_api::{Asked, Audiobook, Chapter, Listed, Page, Part, Place, State, Stored, StoredPart};
use wordperch_store::{Error, Result};

use crate::places;

const SHOWN: &str =
    "b.id,b.connection_id,b.title,b.authors,b.series,r.narrator,r.state,r.length_ms,b.cover IS NOT NULL,
    b.added_at";
const FROM: &str = "FROM audiobook b JOIN audiobook_recording r ON r.id=(SELECT id FROM audiobook_recording
        WHERE audiobook_id=b.id ORDER BY rowid LIMIT 1)";
const OPEN: &str = "b.missing_since IS NULL AND b.connection_id IN (SELECT value FROM json_each(?1))";
const PLACE: &str = "p.part,p.at_ms,
    (SELECT CASE WHEN COUNT(*)=COUNT(e.length_ms) THEN COALESCE(SUM(e.length_ms),0)+p.at_ms END FROM audiobook_part e
     WHERE e.recording_id=p.recording_id AND e.part<p.part),
    p.revision,p.saved_at,p.saved_by";
const BEFORE_PLACE: usize = 10;

fn libraries(asked: Asked<'_>) -> Result<String> {
    serde_json::to_string(asked.libraries).map_err(|_| Error::Failure("invalid_audiobook"))
}

fn listed(row: &Row<'_>) -> rusqlite::Result<Listed> {
    Ok(Listed {
        id: row.get(0)?,
        library: row.get(1)?,
        title: row.get(2)?,
        authors: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
        series: row.get(4)?,
        narrator: row.get(5)?,
        state: State::of(&row.get::<_, String>(6)?).unwrap_or(State::Unreadable),
        length_ms: row.get(7)?,
        cover: row.get(8)?,
        added_at: row.get(9)?,
        place: places::shown(row, BEFORE_PLACE)?,
    })
}

pub(crate) fn list(db: &Connection, asked: Asked<'_>, page: Page) -> Result<(Vec<Listed>, u32)> {
    let libraries = libraries(asked)?;
    let all = db
        .prepare_cached(&format!("SELECT COUNT(*) {FROM} WHERE {OPEN}"))?
        .query_row([&libraries], |r| r.get(0))?;
    let mut query = db.prepare_cached(&format!(
        "SELECT {SHOWN},{PLACE} {FROM} LEFT JOIN audiobook_place p ON p.recording_id=r.id AND p.principal_id=?2
         WHERE {OPEN} ORDER BY b.title COLLATE NOCASE,b.id LIMIT ?3 OFFSET ?4"
    ))?;
    let found = query.query_map(params![libraries, asked.reader, page.limit, page.offset], listed)?;
    Ok((found.collect::<rusqlite::Result<_>>()?, all))
}

pub(crate) struct Playing {
    pub(crate) recording: String,
    pub(crate) version: String,
}

pub(crate) fn playing(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Playing>> {
    let sql = format!("SELECT r.id,r.version {FROM} WHERE {OPEN} AND b.id=?2 AND r.state='ready'");
    Ok(db
        .prepare_cached(&sql)?
        .query_row([&libraries(asked)?, id], |r| {
            Ok(Playing {
                recording: r.get(0)?,
                version: r.get(1)?,
            })
        })
        .optional()?)
}

pub(crate) fn like(db: &Connection, asked: Asked<'_>, version: &str, id: &str) -> Result<Option<Playing>> {
    let sql = format!(
        "SELECT r.id,r.version {FROM} WHERE {OPEN} AND r.state='ready' AND (r.version=?2 OR b.id=?3)
         ORDER BY r.version=?2 DESC,b.id=?3 DESC,b.id LIMIT 1"
    );
    Ok(db
        .prepare_cached(&sql)?
        .query_row(params![libraries(asked)?, version, id], |r| {
            Ok(Playing {
                recording: r.get(0)?,
                version: r.get(1)?,
            })
        })
        .optional()?)
}

#[expect(
    clippy::option_option,
    reason = "a part that isn't there differs from one whose length is unknown"
)]
pub(crate) fn length(db: &Connection, recording: &str, part: u32) -> Result<Option<Option<i64>>> {
    Ok(db
        .prepare_cached("SELECT length_ms FROM audiobook_part WHERE recording_id=? AND part=?")?
        .query_row(params![recording, part], |r| r.get(0))
        .optional()?)
}

fn parts(db: &Connection, recording: &str) -> Result<Vec<Part>> {
    let mut query =
        db.prepare_cached("SELECT format,bytes,length_ms FROM audiobook_part WHERE recording_id=? ORDER BY part")?;
    let parts = query.query_map([recording], |r| {
        Ok(Part {
            format: r.get(0)?,
            bytes: r.get(1)?,
            length_ms: r.get(2)?,
        })
    })?;
    Ok(parts.collect::<rusqlite::Result<_>>()?)
}

fn chapters(db: &Connection, recording: &str) -> Result<Vec<Chapter>> {
    let mut query = db.prepare_cached(
        "SELECT title,part,start_ms,end_ms FROM audiobook_chapter WHERE recording_id=? ORDER BY chapter",
    )?;
    let chapters = query.query_map([recording], |r| {
        Ok(Chapter {
            title: r.get(0)?,
            part: r.get(1)?,
            start_ms: r.get(2)?,
            end_ms: r.get(3)?,
        })
    })?;
    Ok(chapters.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn audiobook(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Audiobook>> {
    let sql = format!(
        "SELECT {SHOWN},{PLACE},b.about,b.language,b.year,r.left_out,r.version,r.id {FROM}
         LEFT JOIN audiobook_place p ON p.recording_id=r.id AND p.principal_id=?2 WHERE {OPEN} AND b.id=?3"
    );
    let found = db
        .prepare_cached(&sql)?
        .query_row(params![libraries(asked)?, asked.reader, id], |r| {
            let book = Audiobook {
                listed: listed(r)?,
                about: r.get(16)?,
                language: r.get(17)?,
                year: r.get(18)?,
                left_out: r.get(19)?,
                version: r.get(20)?,
                parts: Vec::new(),
                chapters: Vec::new(),
            };
            Ok((book, r.get::<_, String>(21)?))
        })
        .optional()?;
    let Some((mut book, recording)) = found else {
        return Ok(None);
    };
    book.parts = parts(db, &recording)?;
    book.chapters = chapters(db, &recording)?;
    Ok(Some(book))
}

pub(crate) fn part(db: &Connection, asked: Asked<'_>, id: &str, part: u32) -> Result<Option<StoredPart>> {
    let sql = format!(
        "SELECT b.connection_id,f.path,f.stamp,f.format {FROM} JOIN audiobook_part f ON f.recording_id=r.id
         WHERE {OPEN} AND b.id=?2 AND f.part=?3 AND r.state='ready'"
    );
    Ok(db
        .prepare_cached(&sql)?
        .query_row(params![libraries(asked)?, id, part], |r| {
            Ok(StoredPart {
                file: Stored {
                    connection: r.get(0)?,
                    path: r.get(1)?,
                },
                stamp: r.get(2)?,
                format: r.get(3)?,
            })
        })
        .optional()?)
}

pub(crate) fn cover(db: &Connection, asked: Asked<'_>, id: &str) -> Result<Option<Stored>> {
    let sql = format!("SELECT b.connection_id,b.cover {FROM} WHERE {OPEN} AND b.id=?2 AND b.cover IS NOT NULL");
    Ok(db
        .prepare_cached(&sql)?
        .query_row([&libraries(asked)?, id], |r| {
            Ok(Stored {
                connection: r.get(0)?,
                path: r.get(1)?,
            })
        })
        .optional()?)
}

pub(crate) fn place(db: &Connection, reader: &str, recording: &str) -> Result<Option<Place>> {
    let sql = format!("SELECT {PLACE} FROM audiobook_place p WHERE p.principal_id=? AND p.recording_id=?");
    let mut query = db.prepare_cached(&sql)?;
    Ok(query
        .query_row([reader, recording], |r| places::shown(r, 0))
        .optional()?
        .flatten())
}
