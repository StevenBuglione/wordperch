use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use wordperch_library_api::catalog::query::{QueryCalls as _, Writers};
use wordperch_library_api::cover_checks::CoverChecks as _;
use wordperch_library_api::first_published::FirstPublished as _;
use wordperch_library_api::home::cinema::Home;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_reading_api::marks::MarksCalls as _;

use super::super::super::browse::book_authors;
use super::super::{State, curated};
use super::Ask;
use crate::Services;

const FINISHED_PERCENT: i32 = 99;

#[derive(Default)]
struct Listed {
    writers: Writers,
    moved: HashSet<String>,
    words: HashMap<String, i64>,
}

fn listed<S: Services>(db: &Connection, state: &State, ask: &Ask, books: &[&str]) -> wordperch_store::Result<Listed> {
    if !ask.source.ready() {
        return Ok(Listed {
            writers: S::LibraryCatalogQuery::view_writers(&ask.view, db, books)?,
            ..Listed::default()
        });
    }
    let every = curated::every::<S>(state, db, ask.keeps)?;
    let libraries = ask.library_ids();
    let mut found = Listed::default();
    let mut several = Vec::new();
    for id in books {
        let mut copies = every
            .copies(id)
            .filter(|book| book.allowed(&libraries, ask.age, &ask.shown))
            .inspect(|book| {
                if book.word_count > 0 {
                    found.words.entry(book.id.clone()).or_insert(book.word_count);
                }
            });
        match (copies.next(), copies.next()) {
            (Some(_), Some(_)) => several.push(*id),
            (Some(only), None) if !only.credited.is_empty() => {
                several.push(*id);
                found.moved.insert(only.id.clone());
            }
            (Some(only), None) => {
                found.writers.insert(only.id.clone(), only.writers.clone());
            }
            _ => {}
        }
    }
    if !several.is_empty() {
        found
            .writers
            .extend(S::LibraryCatalogQuery::view_writers(&ask.view, db, &several)?);
    }
    Ok(found)
}

pub(super) fn with_facts<S: Services>(
    db: &Connection,
    principal: &str,
    catalog: Option<(&State, &Ask)>,
    mut home: Home,
) -> wordperch_store::Result<Home> {
    let ids: HashSet<String> = home.each_book().map(|book| book.id.clone()).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let verdicts = S::ReadingMarks::verdicts(db, principal, &ids)?;
    for (id, state) in S::LibraryCoverChecks::cover_states(db, principal, &ids)? {
        for book in home.each_book().filter(|book| book.id == id) {
            book.cover_state = Some(state.name());
        }
    }
    if let Some((_, ask)) = catalog {
        let recordings = S::LibraryRecordings::recordings(db, &ask.view, principal, &ids)?;
        for book in home.each_book() {
            if let Some(recording) = recordings.get(&book.id) {
                *book = book.clone().recorded(recording.clone());
            }
        }
    }
    let listed = match catalog {
        Some((state, ask)) => listed::<S>(db, state, ask, &ids)?,
        None => Listed::default(),
    };
    let published = S::LibraryFirstPublished::first_published(db, &ids)?;
    for book in home.each_book() {
        book.authors = listed
            .writers
            .get(&book.id)
            .map_or_else(Vec::new, |writers| book_authors(writers));
        if let Some(shown) = book.authors.first().filter(|_| listed.moved.contains(&book.id)) {
            book.author = Some(shown.name.clone());
        }
        if book.words.is_none_or(|words| words <= 0) {
            let known = listed.words.get(&book.id);
            book.words = known.and_then(|words| i32::try_from(*words).ok()).or(book.words);
        }
        book.first_published = published.get(&book.id).copied();
    }
    if verdicts.is_empty() {
        return Ok(home);
    }
    let marks_matter = home.each_book().any(|book| {
        book.progress_percent < FINISHED_PERCENT
            && verdicts
                .get(&book.id)
                .is_some_and(|verdict| verdict.finished_at.is_some())
    });
    let marked: HashSet<String> = if marks_matter {
        S::ReadingMarks::marked(db, principal, "finished")?
            .into_iter()
            .collect()
    } else {
        HashSet::new()
    };
    for book in home.each_book() {
        if let Some(verdict) = verdicts.get(&book.id) {
            let finished = book.progress_percent >= FINISHED_PERCENT || marked.contains(&book.id);
            book.rating.clone_from(&verdict.rating);
            book.finished_at = verdict.finished_at.filter(|_| finished);
        }
    }
    Ok(home)
}
