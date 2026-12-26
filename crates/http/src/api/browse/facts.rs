use rusqlite::Connection;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::cover_checks::CoverChecks as _;
use wordperch_library_api::first_published::FirstPublished as _;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_reading_api::marks::MarksCalls as _;

use super::ShelfBook;
use crate::Services;

pub(in crate::api) fn add_own_facts<S: Services>(
    db: &Connection,
    view: &View,
    principal: &str,
    books: &mut [ShelfBook],
) -> rusqlite::Result<()> {
    let ids: Vec<&str> = books.iter().map(|book| book.id.as_str()).collect();
    let mut verdicts = S::ReadingMarks::verdicts(db, principal, &ids)?;
    let states = S::LibraryCoverChecks::cover_states(db, principal, &ids)?;
    let mut published = S::LibraryFirstPublished::first_published(db, &ids)?;
    let mut recordings = S::LibraryRecordings::recordings(db, view, principal, &ids)?;
    for book in books {
        book.recording = recordings.remove(&book.id);
        book.first_published = published.remove(&book.id);
        book.cover_state = states.get(&book.id).map(|state| state.name());
        let Some(verdict) = verdicts.remove(&book.id) else {
            continue;
        };
        book.rating = verdict.rating;
        book.finished_at = verdict.finished_at.filter(|_| book.status == "finished");
    }
    Ok(())
}
