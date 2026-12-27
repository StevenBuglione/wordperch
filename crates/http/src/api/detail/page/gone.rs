use wordperch_library_api::copies::Gone;
use wordperch_library_api::cover_checks::CoverState;

use super::*;

pub(in crate::api::detail) fn gone_page<S: Services>(
    db: &Connection,
    principal: &str,
    gone: Gone,
    display: bool,
) -> wordperch_store::Result<BookDetail> {
    let id = gone.book;
    let summary = S::LibraryCatalogStates::summaries(db, principal, std::slice::from_ref(&id))?.remove(&id);
    let cover = if display {
        format!("display/covers/{id}")
    } else {
        format!("books/{id}/cover")
    };
    let mut book = cinema_book(&id, &gone.title, "", summary.as_ref(), cover);
    book.author = gone.author.or(book.author);
    book.cover_state = Some(CoverState::None.name());
    if let Some(verdict) = S::ReadingMarks::verdicts(db, principal, &[&id])?.remove(&id) {
        book.rating = verdict.rating;
        book.finished_at = verdict.finished_at;
    }
    let mut detail = load_book_detail::<S>(db, principal, book, false)?;
    detail.sections.clear();
    Ok(detail)
}
