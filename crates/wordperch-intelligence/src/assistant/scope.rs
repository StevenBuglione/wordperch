//! The reader's scope in a book, read from its edition's rows (`askScope`), and what reads it besides X-Ray and the
//! debrief: the recap's scopes and whether the reader's saved place is ahead of what they've read.

use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::recap::{RecapScopes, recap_scopes};
use wordperch_domain::intelligence::scope::{Note, Scope, ask_scope};
use wordperch_domain::reading::reach::place_ahead;
use wordperch_library::notes;
use wordperch_reading::{evidence, position};

use super::KOTLIN_ANSWERS;

/// `askScope` at the reader's confirmed reach in `edition` of `book`.
pub fn read_scope(db: &Connection, principal: &str, edition: &str, book: &str) -> Result<Scope> {
    let place = evidence::confirmed_reach(db, principal, edition)?
        .place()
        .map(|p| (p.href, if p.whole { i32::MAX } else { p.offset }));
    let notes: Vec<Note> = notes::for_book(db, principal, book)?
        .into_iter()
        .map(|n| Note {
            id: n.id,
            href: n.href,
            start: n.start,
            end: n.end,
            quote: n.quote,
            body: n.body,
            chapter: n.chapter,
            placement: n.placement,
        })
        .collect();
    let Some((href, offset)) = place else {
        return Ok(Scope::default());
    };
    let sections: Vec<(String, String)> = db
        .prepare("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut blocks: HashMap<String, Vec<(i32, i32)>> = HashMap::new();
    if sections.iter().any(|(h, _)| *h == href) {
        let mut statement = db.prepare(
            "SELECT href, start_utf16, end_utf16 FROM reading_block WHERE edition_id=? ORDER BY spine_index, start_utf16",
        )?;
        let mut rows = statement.query([edition])?;
        while let Some(row) = rows.next()? {
            blocks.entry(row.get(0)?).or_default().push((row.get(1)?, row.get(2)?));
        }
    }
    ask_scope(&sections, &blocks, Some((&href, offset)), &notes).map_err(|_| Error::Failure(KOTLIN_ANSWERS))
}

/// `recapScopes`' reading: the reader's chapter, their latest sitting and the people named so far, empty for a book
/// they have no edition of.
pub fn recap(db: &Connection, principal: &str, book: &str) -> Result<RecapScopes> {
    let Some(edition) = notes::edition_for(db, principal, book)? else {
        return Ok(RecapScopes::default());
    };
    let scope = read_scope(db, principal, &edition, book)?;
    let done: Vec<(String, i64)> = evidence::completed_chapters(db, principal, &edition)?
        .into_iter()
        .map(|c| (c.href, c.at))
        .collect();
    Ok(recap_scopes(&scope, &done))
}

/// `placeAhead` for the reader's edition of `book`: whether their saved place is further on than what they've read.
pub fn behind(db: &Connection, principal: &str, book: &str) -> Result<bool> {
    let Some(edition) = notes::edition_for(db, principal, book)? else {
        return Ok(false);
    };
    let Some(place) = position::checkpoint(db, principal, &edition)? else {
        return Ok(false);
    };
    let reach = evidence::confirmed_reach(db, principal, &edition)?;
    if reach.done() {
        return Ok(false);
    }
    let hrefs = position::section_hrefs(db, &edition)?;
    Ok(place_ahead(&hrefs, Some((&place.href, place.offset)), &reach))
}
