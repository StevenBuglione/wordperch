mod service;

use std::collections::{HashMap, HashSet};
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
pub use wordperch_reading_api::marks::{Change, Ended, Marks, UpNextOrder, Verdict};
use wordperch_store::{Error, Result};

pub fn marks(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Marks> {
    let set: HashSet<String> = db
        .prepare_cached("SELECT mark FROM reader_book_mark WHERE principal_id=? AND book_id=?")?
        .query_map(params![principal, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let rating = db
        .query_row_cached(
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

pub fn verdicts(db: &Connection, principal: &str, books: &[&str]) -> rusqlite::Result<HashMap<String, Verdict>> {
    if books.is_empty() {
        return Ok(HashMap::new());
    }
    let mut found = HashMap::new();
    let mut statement = db.prepare_cached(
        "SELECT asked.value,
            (SELECT r.rating FROM reader_book_rating r WHERE r.principal_id=?1 AND r.book_id=asked.value) AS rating,
            (SELECT MAX(f.at) FROM reader_finish_event f WHERE f.principal_id=?1 AND f.book_id=asked.value) AS finished_at
         FROM json_each(?2) asked",
    )?;
    let mut rows = statement.query(params![principal, serde_json::json!(books).to_string()])?;
    while let Some(row) = rows.next()? {
        let verdict = Verdict {
            rating: row.get(1)?,
            finished_at: row.get(2)?,
        };
        if verdict != Verdict::default() {
            found.insert(row.get(0)?, verdict);
        }
    }
    Ok(found)
}

pub fn marked(db: &Connection, principal: &str, mark: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT book_id FROM reader_book_mark WHERE principal_id=? AND mark=? ORDER BY at DESC")?
        .query_map(params![principal, mark], |r| r.get(0))?
        .collect()
}

pub fn reorder_up_next(db: &Connection, principal: &str, books: &[String], now: i64) -> rusqlite::Result<()> {
    let queued: HashSet<String> = marked(db, principal, "next")?.into_iter().collect();
    let mut seen = HashSet::new();
    let mut update =
        db.prepare_cached("UPDATE reader_book_mark SET at=? WHERE principal_id=? AND book_id=? AND mark='next'")?;
    let order = books
        .iter()
        .filter(|b| seen.insert(b.as_str()))
        .filter(|b| queued.contains(*b));
    for (i, book) in (0_i64..).zip(order) {
        update.execute(params![now - i, principal, book])?;
    }
    Ok(())
}

pub fn mark<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    change: &Change,
    now: i64,
) -> Result<Marks> {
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
            finish::<L>(db, principal, book, now, now)?;
        }
        set(db, principal, book, name, on, now)?;
    }
    if change.finished == Some(true) {
        set(db, principal, book, "next", false, now)?;
    }
    Ok(marks(db, principal, book)?)
}

fn finish<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    at: i64,
    now: i64,
) -> Result<bool> {
    let inserted = db.execute(
        "INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,'mark')",
        params![principal, book, at],
    )?;
    if inserted == 1 {
        let subject = format!("{book}@{at}");
        let event = wordperch_library_api::events::Event {
            principal,
            kind: wordperch_library_api::events::BOOK_FINISHED,
            subject: &subject,
            book,
            data: "{}",
        };
        L::emit_event(db, event, now)?;
    }
    Ok(inserted == 1)
}

pub fn finished_on<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
    ended: Ended,
    now: i64,
) -> Result<Marks> {
    let at = ended.at.min(now);
    if at < crate::stats::EARLIEST_FINISH {
        return Err(Error::Failure("invalid_finish"));
    }
    if !marks(db, principal, book)?.finished && finish::<L>(db, principal, book, at, now)? {
        let begun = ended.begun.max(crate::starts::begun_at(db, principal, book)?);
        if begun.is_none_or(|begun| begun <= at) {
            set(db, principal, book, "finished", true, at)?;
            set(db, principal, book, "next", false, now)?;
        }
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

pub fn start_over(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<()> {
    crate::starts::begin_after(db, principal, book, "")?;
    let editions = "AND edition_id IN (SELECT id FROM reading_edition
        WHERE series_id=?2 OR series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))";
    for table in ["reading_checkpoint_receipt", "reading_checkpoint"] {
        db.execute(
            &format!("DELETE FROM {table} WHERE principal_id=?1 {editions}"),
            params![principal, book],
        )?;
    }
    db.execute(
        "DELETE FROM reader_book_mark WHERE principal_id=? AND book_id=? AND mark='finished'",
        params![principal, book],
    )?;
    Ok(())
}

pub fn finished_at(db: &Connection, principal: &str, book: &str) -> Result<Option<i64>> {
    Ok(db.query_row_cached(
        "SELECT MAX(at) FROM reader_finish_event WHERE principal_id=? AND book_id=?",
        [principal, book],
        |r| r.get(0),
    )?)
}

pub fn finish_order(db: &Connection, principal: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT book_id, at FROM reader_finish_event WHERE principal_id=? ORDER BY at")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
