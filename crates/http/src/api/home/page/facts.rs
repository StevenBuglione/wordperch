use std::collections::HashSet;

use rusqlite::Connection;
use wordperch_library_api::home::cinema::Home;
use wordperch_reading_api::marks::MarksCalls as _;

use crate::Services;

const FINISHED_PERCENT: i32 = 99;

pub(super) fn with_facts<S: Services>(
    db: &Connection,
    principal: &str,
    mut home: Home,
) -> wordperch_store::Result<Home> {
    let ids: HashSet<String> = home.each_book().map(|book| book.id.clone()).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let verdicts = S::ReadingMarks::verdicts(db, principal, &ids)?;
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
