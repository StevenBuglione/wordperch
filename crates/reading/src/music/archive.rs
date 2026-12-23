use rusqlite::{Connection, params};
use serde::Serialize;
use wordperch_reading_api::library::Library;
use wordperch_reading_api::music::{Choice, Kind};
use wordperch_reading_api::restore::{Here, Incoming};
use wordperch_store::{Result, Sqlite};

use super::choice_of;
use crate::archive::Names;
use crate::restore::Tally;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Music {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub kind: Kind,
    pub source: String,
    pub item: String,
    pub item_title: String,
    pub updated_at: i64,
}

pub(crate) fn exported<L: Library<Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<Vec<Music>> {
    let mut query = db.prepare_cached(
        "SELECT book_id, edition_id, href, updated_at, kind, source, item, title FROM reader_music
         WHERE principal_id=? ORDER BY book_id, edition_id, href",
    )?;
    let mut rows = query.query([principal])?;
    let mut music = Vec::new();
    while let Some(row) = rows.next()? {
        let (book_id, edition): (String, String) = (row.get(0)?, row.get(1)?);
        let choice = choice_of(row, 4)?;
        music.push(Music {
            title: names.title::<L>(&book_id)?,
            edition_sha256: names.sha(&edition)?,
            book_id,
            href: row.get(2)?,
            updated_at: row.get(3)?,
            kind: choice.kind,
            source: choice.source,
            item: choice.item,
            item_title: choice.title,
        });
    }
    Ok(music)
}

pub(crate) fn restore(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for music in &archive.music {
        let choice = Choice {
            kind: music.kind,
            source: music.source.clone(),
            item: music.item.clone(),
            title: music.item_title.clone(),
        };
        if !choice.valid() {
            continue;
        }
        let edition = if music.href.is_empty() {
            here.visible.contains(&music.book_id).then_some("")
        } else {
            here.editions.get(&music.book_id).map(|(edition, _)| edition.as_str())
        };
        let Some(edition) = edition else {
            tally.missing(&music.title);
            continue;
        };
        if !music.href.is_empty() && crate::position::section_text(db, edition, &music.href)?.is_none() {
            continue;
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_music(principal_id, book_id, edition_id, href, kind, source, item, title, updated_at)
             VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                principal,
                music.book_id,
                edition,
                music.href,
                choice.kind.name(),
                choice.source,
                choice.item,
                choice.title,
                music.updated_at.min(now)
            ],
        )?;
        tally.counted(added, |report| &mut report.music);
    }
    Ok(())
}
