mod service;

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::BookState;
pub use wordperch_library_api::recordings::Recording;
use wordperch_store::CachedReads as _;

use crate::catalog::query::{JOINED, opened_by, view_visible};

const FINISHED: i32 = 99;
const HEARD: &str = "p.at_ms+COALESCE((SELECT sum(q.length_ms) FROM audiobook_part q
    WHERE q.recording_id=p.recording_id AND q.part<p.part),0)";

pub(crate) struct Heard {
    pub(crate) saved_at: i64,
    percent: i32,
}

fn percent(heard: i64, length: Option<i64>) -> i32 {
    let Some(length) = length.filter(|length| *length > 0) else {
        return 0;
    };
    i32::try_from(heard.saturating_mul(100) / length)
        .unwrap_or(100)
        .clamp(0, 100)
}

impl Heard {
    pub(crate) fn state(&self, db: &Connection, principal: &str) -> rusqlite::Result<BookState> {
        let recency = db.query_row_cached(
            "SELECT COALESCE(MAX(r.rowid),0) FROM reading_checkpoint c JOIN reading_checkpoint_receipt r
                 ON r.principal_id=c.principal_id AND r.edition_id=c.edition_id
             WHERE c.principal_id=? AND c.saved_at<=?",
            params![principal, self.saved_at],
            |row| row.get(0),
        )?;
        Ok(BookState {
            status: if self.percent >= FINISHED {
                "finished"
            } else {
                "reading"
            },
            percent: self.percent,
            recency,
            started_in: None,
            estimate: false,
            words: None,
        })
    }
}

fn any(db: &Connection) -> rusqlite::Result<bool> {
    let first = db.query_row_cached(
        "SELECT 1 FROM catalog_book INDEXED BY catalog_book_recording WHERE recorded=1 LIMIT 1",
        [],
        |_| Ok(()),
    );
    Ok(first.optional()?.is_some())
}

fn heard_in(
    db: &Connection,
    principal: &str,
    book: Option<&str>,
    within: Option<&View>,
) -> rusqlite::Result<Vec<(String, Heard)>> {
    if !any(db)? {
        return Ok(Vec::new());
    }
    let of = if book.is_some() { "AND b.book_id=?2" } else { "" };
    let sql = format!(
        "SELECT b.book_id,{HEARD},r.length_ms,p.saved_at FROM audiobook_place p
         CROSS JOIN audiobook_recording r ON r.id=p.recording_id
         CROSS JOIN library_copy c ON c.connection_id='native-folders' AND c.upstream_chapter=r.audiobook_id
         CROSS JOIN catalog_book b ON b.copy_id=c.id
         WHERE p.principal_id=?1 {of}{} ORDER BY p.saved_at,p.recording_id",
        opened_by(within)
    );
    let args: Vec<&str> = std::iter::once(principal).chain(book).collect();
    db.prepare_cached(&sql)?
        .query_map(rusqlite::params_from_iter(args), |row| {
            Ok((
                row.get(0)?,
                Heard {
                    percent: percent(row.get(1)?, row.get(2)?),
                    saved_at: row.get(3)?,
                },
            ))
        })?
        .collect()
}

pub(crate) fn heard(
    db: &Connection,
    principal: &str,
    within: Option<&View>,
) -> rusqlite::Result<HashMap<String, Heard>> {
    Ok(heard_in(db, principal, None, within)?.into_iter().collect())
}

pub(crate) fn heard_of(
    db: &Connection,
    principal: &str,
    book: &str,
    within: Option<&View>,
) -> rusqlite::Result<Option<Heard>> {
    Ok(heard_in(db, principal, Some(book), within)?
        .pop()
        .map(|(_, heard)| heard))
}

struct Found {
    book: String,
    recording: Recording,
}

fn found(db: &Connection, view: &View, principal: &str, books: &str) -> rusqlite::Result<Vec<Found>> {
    let sql = format!(
        "SELECT b.book_id,a.id,r.state='ready',r.narrator,r.length_ms,{HEARD},p.saved_at,
         (SELECT CASE WHEN min(f.format)=max(f.format) THEN min(f.format) END FROM audiobook_part f
          WHERE f.recording_id=r.id) {JOINED}
         CROSS JOIN library_copy c ON c.id=b.copy_id CROSS JOIN audiobook a ON a.id=c.upstream_chapter
         CROSS JOIN audiobook_recording r ON r.audiobook_id=a.id
         LEFT JOIN audiobook_place p ON p.recording_id=r.id AND p.principal_id=?1
         WHERE b.recorded=1 AND b.book_id IN (SELECT value FROM json_each(?2)) AND {}
         ORDER BY p.saved_at,r.state='ready',a.added_at DESC,r.id",
        view_visible(view)
    );
    db.prepare_cached(&sql)?
        .query_map([principal, books], |row| {
            let (length_ms, heard): (Option<i64>, Option<i64>) = (row.get(4)?, row.get(5)?);
            Ok(Found {
                book: row.get(0)?,
                recording: Recording {
                    id: row.get(1)?,
                    alone: true,
                    playable: row.get(2)?,
                    format: row.get(7)?,
                    narrator: row.get(3)?,
                    length_ms,
                    left_ms: length_ms.map(|length| (length - heard.unwrap_or(0)).max(0)),
                    percent: heard.map(|heard| percent(heard, length_ms)),
                    latest: heard.is_some(),
                    saved_at: row.get(6)?,
                },
            })
        })?
        .collect()
}

fn with_text(db: &Connection, view: &View, books: &str) -> rusqlite::Result<HashSet<String>> {
    let sql = format!(
        "SELECT DISTINCT b.book_id {JOINED} WHERE b.recorded=0 AND b.book_id IN (SELECT value FROM json_each(?))
         AND {}",
        view_visible(view)
    );
    db.prepare_cached(&sql)?.query_map([books], |row| row.get(0))?.collect()
}

fn read_last(db: &Connection, principal: &str, books: &str) -> rusqlite::Result<HashMap<String, i64>> {
    db.prepare_cached(
        "SELECT COALESCE(a.work_id,e.series_id) book,max(c.saved_at) FROM reading_checkpoint c
         JOIN reading_edition e ON e.id=c.edition_id LEFT JOIN work_alias a ON a.alias=e.series_id
         WHERE c.principal_id=? AND book IN (SELECT value FROM json_each(?)) GROUP BY book",
    )?
    .query_map([principal, books], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

fn listed<'a>(books: impl IntoIterator<Item = &'a str>) -> String {
    serde_json::Value::from_iter(books).to_string()
}

pub fn recordings(
    db: &Connection,
    view: &View,
    principal: &str,
    books: &[&str],
) -> rusqlite::Result<HashMap<String, Recording>> {
    if books.is_empty() || !any(db)? {
        return Ok(HashMap::new());
    }
    let mut all: HashMap<String, Recording> = found(db, view, principal, &listed(books.iter().copied()))?
        .into_iter()
        .map(|found| (found.book, found.recording))
        .collect();
    if all.is_empty() {
        return Ok(all);
    }
    let books = listed(all.keys().map(String::as_str));
    for book in with_text(db, view, &books)? {
        if let Some(recording) = all.get_mut(&book) {
            recording.alone = false;
        }
    }
    for (book, read) in read_last(db, principal, &books)? {
        if let Some(recording) = all.get_mut(&book) {
            recording.latest = recording.saved_at.is_some_and(|heard| heard >= read);
        }
    }
    Ok(all)
}

pub fn audiobooks_of(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached(
        "SELECT c.upstream_chapter FROM catalog_book b JOIN library_copy c ON c.id=b.copy_id
         WHERE b.recorded=1 AND b.book_id=?",
    )?
    .query_map([book], |row| row.get(0))?
    .collect()
}

pub fn book_of(db: &Connection, audiobook: &str) -> rusqlite::Result<Option<String>> {
    db.prepare_cached(
        "SELECT b.book_id FROM catalog_book b JOIN library_copy c ON c.id=b.copy_id
         WHERE b.recorded=1 AND c.upstream_chapter=?",
    )?
    .query_row([audiobook], |row| row.get(0))
    .optional()
}

pub fn recorded(db: &Connection, view: &View) -> rusqlite::Result<Vec<String>> {
    if !any(db)? {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT DISTINCT b.book_id {JOINED} WHERE b.recorded=1 AND {}",
        view_visible(view)
    );
    db.prepare_cached(&sql)?.query_map([], |row| row.get(0))?.collect()
}

pub fn listening(db: &Connection, view: &View, principal: &str) -> rusqlite::Result<Vec<(String, i64)>> {
    let heard = heard(db, principal, view.limit())?;
    let begun: Vec<&str> = heard
        .iter()
        .filter(|(_, heard)| heard.percent < FINISHED)
        .map(|(book, _)| book.as_str())
        .collect();
    let mut found: Vec<(String, i64)> = recordings(db, view, principal, &begun)?
        .into_iter()
        .filter(|(_, recording)| recording.latest)
        .filter_map(|(book, recording)| Some((book, recording.saved_at?)))
        .collect();
    found.sort_by(|(a, earlier), (b, later)| later.cmp(earlier).then_with(|| a.cmp(b)));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn a_recording_of_unknown_length_has_begun_at_nought() {
        assert_eq!(percent(5_000, None), 0);
        assert_eq!(percent(5_000, Some(0)), 0);
        assert_eq!(percent(5_000, Some(10_000)), 50);
        assert_eq!(percent(99_000, Some(10_000)), 100);
    }
}
