use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use wordperch_library_api::catalog::query::{QueryCalls as _, View};
use wordperch_library_api::cover_checks::CoverChecks as _;
use wordperch_library_api::first_published::FirstPublished as _;
use wordperch_library_api::home::cinema::Home;
use wordperch_reading_api::marks::MarksCalls as _;

use super::super::super::browse::book_authors;
use crate::Services;

const FINISHED_PERCENT: i32 = 99;

pub(super) fn with_facts<S: Services>(
    db: &Connection,
    principal: &str,
    view: Option<&View>,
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
    let writers = match view {
        Some(view) => S::LibraryCatalogQuery::view_writers(view, db, &ids)?,
        None => HashMap::new(),
    };
    let published = S::LibraryFirstPublished::first_published(db, &ids)?;
    for book in home.each_book() {
        book.authors = writers
            .get(&book.id)
            .map_or_else(Vec::new, |writers| book_authors(writers));
        book.first_published = published.get(&book.id).copied();
    }
    if verdicts.is_empty() {
        return Ok(home);
    }
    let marked: HashSet<String> = S::ReadingMarks::marked(db, principal, "finished")?
        .into_iter()
        .collect();
    for book in home.each_book() {
        if let Some(verdict) = verdicts.get(&book.id) {
            let finished = book.progress_percent >= FINISHED_PERCENT || marked.contains(&book.id);
            book.rating.clone_from(&verdict.rating);
            book.finished_at = verdict.finished_at.filter(|_| finished);
        }
    }
    Ok(home)
}
