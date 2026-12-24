use rusqlite::Connection;
use wordperch_reading_api::marks::MarksCalls as _;

use super::ShelfBook;
use crate::Services;

pub(in crate::api) fn add_own_facts<S: Services>(
    db: &Connection,
    principal: &str,
    books: &mut [ShelfBook],
) -> rusqlite::Result<()> {
    let ids: Vec<&str> = books.iter().map(|book| book.id.as_str()).collect();
    let mut verdicts = S::ReadingMarks::verdicts(db, principal, &ids)?;
    for book in books {
        let Some(verdict) = verdicts.remove(&book.id) else {
            continue;
        };
        book.rating = verdict.rating;
        book.finished_at = verdict.finished_at.filter(|_| book.status == "finished");
    }
    Ok(())
}
