//! The reader's own marks on a book (finished, hidden, up next, a rating) and the order of Up next (Kotlin
//! `ReaderAccountStore.marks`, `marked`, `reorderUpNext`). Marking a book stays in Kotlin until the per-book access
//! check moves.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

/// `BookMarks`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Marks {
    pub finished: bool,
    pub hidden: bool,
    pub next: bool,
    pub rating: Option<String>,
}

/// `UpNextOrder`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpNextOrder {
    pub books: Vec<String>,
}

impl UpNextOrder {
    /// At most 200 books, each ID 1 to 64 characters.
    pub fn valid(&self) -> bool {
        self.books.len() <= 200
            && self
                .books
                .iter()
                .all(|b| (1..=64).contains(&wordperch_domain::kotlin::utf16_len(b)))
    }
}

pub fn marks(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Marks> {
    let set: HashSet<String> = db
        .prepare("SELECT mark FROM reader_book_mark WHERE principal_id=? AND book_id=?")?
        .query_map(params![principal, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let rating = db
        .query_row(
            "SELECT rating FROM reader_book_rating WHERE principal_id=? AND book_id=?",
            params![principal, book],
            |r| r.get(0),
        )
        .optional()?;
    Ok(Marks {
        finished: set.contains("finished"),
        hidden: set.contains("hidden"),
        next: set.contains("next"),
        rating,
    })
}

/// Every book the reader marked one way, newest first.
pub fn marked(db: &Connection, principal: &str, mark: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT book_id FROM reader_book_mark WHERE principal_id=? AND mark=? ORDER BY at DESC")?
        .query_map(params![principal, mark], |r| r.get(0))?
        .collect()
}

/// Puts the reader's Up next in `books`' order, first first. Books not up next are left alone.
pub fn reorder_up_next(db: &Connection, principal: &str, books: &[String], now: i64) -> rusqlite::Result<()> {
    let queued: HashSet<String> = marked(db, principal, "next")?.into_iter().collect();
    let mut seen = HashSet::new();
    let mut update =
        db.prepare("UPDATE reader_book_mark SET at=? WHERE principal_id=? AND book_id=? AND mark='next'")?;
    // Up next is listed newest mark first, so the first book gets the latest time.
    let order = books
        .iter()
        .filter(|b| seen.insert(b.as_str()))
        .filter(|b| queued.contains(*b));
    for (i, book) in (0_i64..).zip(order) {
        update.execute(params![now - i, principal, book])?;
    }
    Ok(())
}
