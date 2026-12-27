use std::collections::{BTreeMap, HashMap};

use crate::rules::ask::{SourceRequest, StudySource, study_sources};
use crate::rules::recap::{RecapScopes, recap_scopes};
use crate::rules::scope::{Note, Scope, ask_scope, numbered};
use rusqlite::Connection;
use wordperch_core::reading::reach::place_ahead;
use wordperch_store::{Error, Result};

pub fn read_scope<C: crate::Config>(db: &Connection, principal: &str, edition: &str, book: &str) -> Result<Scope> {
    let place = <C::Evidence as wordperch_reading_api::evidence::Evidence<wordperch_store::Sqlite>>::confirmed_reach(
        db, principal, edition,
    )?
    .place()
    .map(|p| (p.href, if p.whole { i32::MAX } else { p.offset }));
    let notes: Vec<Note> =
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::for_book(db, principal, book)?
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
    let place = (href.as_str(), offset);
    let scope = ask_scope(&sections, &blocks, Some(place), &notes).map_err(|thrown| Error::Unhandled(thrown.0))?;
    let begins =
        <C::Printed as wordperch_reading_api::printed::Printed<wordperch_store::Sqlite>>::chapters(db, edition)?;
    Ok(numbered(scope, &begins, place))
}

pub fn sources<C: crate::Config>(
    db: &Connection,
    edition: &str,
    scope: &Scope,
    request: &SourceRequest,
) -> Result<Vec<StudySource>> {
    let mut sources = study_sources(scope, request);
    for source in sources.iter_mut().filter(|source| !scope.prints(source.chapter)) {
        source.chapter_title =
            <C::Printed as wordperch_reading_api::printed::Printed<wordperch_store::Sqlite>>::chapter_name(
                db,
                edition,
                &source.href,
                source.start,
            )?;
    }
    Ok(sources)
}

pub fn last_printed<C: crate::Config>(db: &Connection, edition: &str) -> Result<Option<i32>> {
    let begins =
        <C::Printed as wordperch_reading_api::printed::Printed<wordperch_store::Sqlite>>::chapters(db, edition)?;
    Ok(begins.iter().filter_map(|one| one.number).max())
}

pub fn chapters<C: crate::Config>(db: &Connection, edition: &str) -> Result<i32> {
    if let Some(last) = last_printed::<C>(db, edition)? {
        return Ok(last);
    }
    let last = <C::Position as wordperch_reading_api::position::Position<wordperch_store::Sqlite>>::section_hrefs(
        db, edition,
    )?
    .pop();
    let counted = |href: String| {
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::chapter(db, edition, &href)
    };
    Ok(last.map(counted).transpose()?.flatten().unwrap_or(1))
}

pub fn unread(db: &Connection, edition: &str, read: &BTreeMap<String, i32>) -> Result<String> {
    let mut statement =
        db.prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?;
    let mut rows = statement.query([edition])?;
    let mut rest = String::new();
    while let Some(row) = rows.next()? {
        let (href, text): (String, String) = (row.get(0)?, row.get(1)?);
        let end = read.get(&href).copied().unwrap_or(0);
        let mut unit = 0;
        rest.extend(text.chars().skip_while(|c| {
            let before = unit < end;
            unit += i32::try_from(c.len_utf16()).unwrap_or(1);
            before
        }));
        rest.push('\n');
    }
    Ok(rest)
}

pub fn recap<C: crate::Config>(db: &Connection, principal: &str, book: &str) -> Result<RecapScopes> {
    let Some(edition) =
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::edition_for(db, principal, book)?
    else {
        return Ok(RecapScopes::default());
    };
    let scope = read_scope::<C>(db, principal, &edition, book)?;
    let done: Vec<(String, i64)> = <C::Evidence as wordperch_reading_api::evidence::Evidence<
        wordperch_store::Sqlite,
    >>::completed_chapters(db, principal, &edition)?
    .into_iter()
    .map(|c| (c.href, c.at))
    .collect();
    Ok(recap_scopes(&scope, &done))
}

pub fn behind<C: crate::Config>(db: &Connection, principal: &str, book: &str) -> Result<bool> {
    let Some(edition) =
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::edition_for(db, principal, book)?
    else {
        return Ok(false);
    };
    let Some(place) = <C::Position as wordperch_reading_api::position::Position<wordperch_store::Sqlite>>::checkpoint(
        db, principal, &edition,
    )?
    else {
        return Ok(false);
    };
    let reach = <C::Evidence as wordperch_reading_api::evidence::Evidence<wordperch_store::Sqlite>>::confirmed_reach(
        db, principal, &edition,
    )?;
    if reach.done() {
        return Ok(false);
    }
    let hrefs = <C::Position as wordperch_reading_api::position::Position<wordperch_store::Sqlite>>::section_hrefs(
        db, &edition,
    )?;
    Ok(place_ahead(&hrefs, Some((&place.href, place.offset)), &reach))
}
