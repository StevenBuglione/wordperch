use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use wordperch_library_api::catalog::query::{Brief, Grouping, QueryCalls as _};
use wordperch_library_api::catalog::states::{BookState, States as _};
use wordperch_library_api::highlights::{Highlights as _, Older};
use wordperch_library_api::home::cinema::BroughtBack;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::position::Position as _;
use wordperch_store::{Error, Result, Store, now};

use super::Ask;
use crate::Services;

const STRIDE: i64 = 7919;

pub(super) fn brought_back<S: Services>(store: &Store, ask: &Ask) -> Result<Option<BroughtBack>> {
    let principal = &ask.reader.grant.id;
    let kept = |db: &Connection| -> Result<_> { Ok(S::LibraryHighlights::brought_back(db, principal, ask.day)?) };
    let mut note = store.read(kept)?;
    if note.is_none() && ask.reader.key_libraries.is_none() {
        let older = store.read(|db| Ok::<_, Error>(S::LibraryHighlights::older(db, principal, now(), ask.day)?))?;
        if older.is_empty() {
            return Ok(None);
        }
        let chosen = store.read(|db| chosen::<S>(db, ask, older))?;
        note = store.write(|tx| {
            S::LibraryHighlights::bring_back(tx, principal, ask.day, chosen.as_deref())?;
            kept(tx)
        })?;
    }
    let Some(note) = note.flatten() else {
        return Ok(None);
    };
    store.read(|db| Ok::<_, Error>(shown::<S>(db, ask, note)?))
}

fn hidden<S: Services>(db: &Connection, ask: &Ask) -> rusqlite::Result<HashSet<String>> {
    let hidden = S::ReadingMarks::marked(db, &ask.reader.grant.id, "hidden")?;
    Ok(hidden.into_iter().collect())
}

fn shown<S: Services>(db: &Connection, ask: &Ask, note: Older) -> rusqlite::Result<Option<BroughtBack>> {
    if hidden::<S>(db, ask)?.contains(&note.book) {
        return Ok(None);
    }
    let book = S::LibraryCatalogQuery::view_briefs(&ask.view, db, &[&note.book])?.remove(&note.book);
    Ok(book.map(|book| BroughtBack {
        id: note.id,
        quote: note.quote,
        book_id: note.book,
        book_title: book.title,
        author: book.author,
        chapter: note.chapter.filter(|chapter| *chapter > 0),
        href: note.is_placed.then(|| format!("{}#{}", note.href, note.start)),
        edition: note.edition,
        chapter_title: None,
        created_at: note.created_at,
    }))
}

fn chosen<S: Services>(db: &Connection, ask: &Ask, mut older: Vec<Older>) -> Result<Option<String>> {
    let states = S::LibraryCatalogStates::reading_states(db, &ask.reader.grant.id, ask.view.limit())?;
    let hidden = hidden::<S>(db, ask)?;
    let books: HashSet<&str> = older.iter().map(|note| note.book.as_str()).collect();
    let books: Vec<&str> = books.into_iter().filter(|book| !hidden.contains(*book)).collect();
    let briefs = S::LibraryCatalogQuery::view_briefs(&ask.view, db, &books)?;
    let later = still_to_come::<S>(db, ask, &briefs, &states)?;
    older.retain(|note| briefs.contains_key(&note.book) && !later.contains(&note.book));
    let first = i64::try_from(older.len())
        .ok()
        .and_then(|many| (ask.day.epoch_day() * STRIDE).checked_rem_euclid(many))
        .and_then(|first| usize::try_from(first).ok())
        .unwrap_or(0);
    older.rotate_left(first);
    for note in older {
        if is_read::<S>(db, ask, &note, states.get(&note.book))? {
            return Ok(Some(note.id));
        }
    }
    Ok(None)
}

fn still_to_come<S: Services>(
    db: &Connection,
    ask: &Ask,
    briefs: &HashMap<String, Brief>,
    states: &HashMap<String, BookState>,
) -> rusqlite::Result<HashSet<String>> {
    let series: HashSet<&String> = briefs.values().map(|book| &book.series).collect();
    let series: Vec<String> = series.into_iter().cloned().collect();
    let mut later = HashSet::new();
    for group in S::LibraryCatalogQuery::view_groups(&ask.view, db, Grouping::Series, Some(&series))? {
        let reading = group
            .books
            .iter()
            .enumerate()
            .filter_map(|(at, book)| {
                Some((
                    at,
                    states.get(&book.id).filter(|state| state.status == "reading")?.recency,
                ))
            })
            .min_by_key(|(_, recency)| Reverse(*recency));
        if let Some((at, _)) = reading {
            later.extend(group.books.into_iter().skip(at + 1).map(|book| book.id));
        }
    }
    Ok(later)
}

fn is_read<S: Services>(db: &Connection, ask: &Ask, note: &Older, state: Option<&BookState>) -> Result<bool> {
    let Some(state) = state.filter(|state| state.status != "unread") else {
        return Ok(false);
    };
    if state.status == "finished" {
        return Ok(true);
    }
    let place = S::LibraryCatalogStates::summaries(db, &ask.reader.grant.id, std::slice::from_ref(&note.book))?
        .remove(&note.book)
        .filter(|place| place.checkpoint && place.edition == note.edition);
    if let Some(place) = place {
        let sections = S::ReadingPosition::section_hrefs(db, &note.edition)?;
        let section = |href: &str| sections.iter().position(|known| known == href);
        let noted = section(&note.href);
        let reached = place.href.as_deref().and_then(section);
        return Ok(noted.is_some() && (noted, note.start) <= (reached, place.offset));
    }
    let noted = S::LibraryCatalogStates::position(db, &note.edition, Some(&note.href), note.start)?;
    Ok(noted.chapter.is_some() && noted.percent <= state.percent)
}
