//! The reader's own marks on a book (finished, hidden, up next, a rating) and the order of Up next (Kotlin
//! `ReaderAccountStore.marks`, `mark`, `marked`, `reorderUpNext`, `startOver`). The caller checks the reader's
//! access to the book first where Kotlin does.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};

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

/// `BookMarksChange`: each mark to set or clear; a rating of `loved`, `liked` or `not`, or `""` to clear it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub finished: Option<bool>,
    #[serde(default)]
    pub hidden: Option<bool>,
    #[serde(default)]
    pub next: Option<bool>,
    #[serde(default)]
    pub rating: Option<String>,
}

/// Marks a book (`ReaderAccountStore.mark`). Each finish is kept, even when the book is read again or unmarked, and
/// automations hear of it; a finished book is no longer up next. A rating Kotlin doesn't know is
/// `invalid_preferences`.
pub fn mark(db: &Connection, principal: &str, book: &str, change: &Change, now: i64) -> Result<Marks> {
    match change.rating.as_deref() {
        None => {}
        Some("") => {
            db.execute(
                "DELETE FROM reader_book_rating WHERE principal_id=? AND book_id=?",
                params![principal, book],
            )?;
        }
        Some(rating @ ("loved" | "liked" | "not")) => {
            db.execute(
                "INSERT OR REPLACE INTO reader_book_rating(principal_id, book_id, rating, at) VALUES(?,?,?,?)",
                params![principal, book, rating, now],
            )?;
        }
        Some(_) => return Err(Error::Failure("invalid_preferences")),
    }
    for (name, on) in [
        ("finished", change.finished),
        ("hidden", change.hidden),
        ("next", change.next),
    ] {
        let Some(on) = on else { continue };
        if name == "finished" && on && !marks(db, principal, book)?.finished {
            let inserted = db.execute(
                "INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,'mark')",
                params![principal, book, now],
            )?;
            if inserted == 1 {
                let subject = format!("{book}@{now}");
                wordperch_library::events::emit(
                    db,
                    principal,
                    wordperch_library::events::BOOK_FINISHED,
                    &subject,
                    book,
                    "{}",
                    now,
                )?;
            }
        }
        set(db, principal, book, name, on, now)?;
    }
    if change.finished == Some(true) {
        set(db, principal, book, "next", false, now)?;
    }
    Ok(marks(db, principal, book)?)
}

fn set(db: &Connection, principal: &str, book: &str, name: &str, on: bool, now: i64) -> rusqlite::Result<()> {
    if on {
        db.execute(
            "INSERT OR REPLACE INTO reader_book_mark(principal_id, book_id, mark, at) VALUES(?,?,?,?)",
            params![principal, book, name, now],
        )?;
    } else {
        db.execute(
            "DELETE FROM reader_book_mark WHERE principal_id=? AND book_id=? AND mark=?",
            params![principal, book, name],
        )?;
    }
    Ok(())
}

/// Starts a book again (`ReaderAccountStore.startOver`): its place goes, with the place's receipts, and it is no
/// longer finished. Notes, confirmed reading and Kavita stay.
pub fn start_over(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<()> {
    let editions = "AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)";
    for table in ["reading_checkpoint_receipt", "reading_checkpoint"] {
        db.execute(
            &format!("DELETE FROM {table} WHERE principal_id=? {editions}"),
            params![principal, book],
        )?;
    }
    db.execute(
        "DELETE FROM reader_book_mark WHERE principal_id=? AND book_id=? AND mark='finished'",
        params![principal, book],
    )?;
    Ok(())
}
