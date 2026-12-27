use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_reading_api::stats::Finish;
use wordperch_store::{CachedReads as _, Result};

const HOUR: i64 = 3_600;
const LETTERS_A_WORD: i64 = 6;
const SHORTEST_LEAP: i64 = 4_000;
const LONGEST_LEAP: i64 = 60_000;

fn editions(db: &Connection, book: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT id FROM reading_edition
             WHERE series_id=?1 OR series_id IN (SELECT alias FROM work_alias WHERE work_id=?1)",
        )?
        .query_map([book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn last_place(db: &Connection, principal: &str, book: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT operation_id FROM reading_checkpoint_receipt WHERE principal_id=?1 AND edition_id IN
                (SELECT id FROM reading_edition WHERE series_id=?2
                    OR series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
             ORDER BY rowid DESC LIMIT 1",
            [principal, book],
            |r| r.get(0),
        )
        .optional()?)
}

struct Laid {
    starts: HashMap<String, i64>,
    letters: i64,
}

fn laid(db: &Connection, edition: &str) -> Result<Laid> {
    let mut sections =
        db.prepare_cached("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?;
    let mut laid = Laid {
        starts: HashMap::new(),
        letters: 0,
    };
    for section in sections.query_map([edition], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (href, length) = section?;
        laid.starts.entry(href).or_insert(laid.letters);
        laid.letters += length;
    }
    Ok(laid)
}

fn gone_forward(places: impl Iterator<Item = i64>, longest: i64) -> i64 {
    let mut last: Option<i64> = None;
    let mut total = 0;
    for place in places {
        let step = last.map_or(0, |last| place - last);
        if (1..=longest).contains(&step) {
            total += step;
        }
        last = Some(place);
    }
    total
}

fn turned(db: &Connection, principal: &str, edition: &str, laid: &Laid, after: i64) -> Result<i64> {
    let places: Vec<(String, i64)> = db
        .prepare_cached(
            "SELECT href, utf16_offset FROM reading_checkpoint_receipt
             WHERE principal_id=? AND edition_id=? AND rowid>? ORDER BY rowid",
        )?
        .query_map(params![principal, edition, after], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let at = |(href, offset): &(String, i64)| laid.starts.get(href).map(|start| start + offset);
    let longest = (laid.letters / 10).clamp(SHORTEST_LEAP, LONGEST_LEAP);
    Ok(gone_forward(places.iter().filter_map(at), longest))
}

fn timed(db: &Connection, principal: &str, book: &str, at: i64) -> Result<i64> {
    let words: i64 = db.query_row_cached(
        "SELECT coalesce(SUM(words), 0) FROM reader_reading_time WHERE principal_id=?1 AND hour>?3
            AND (book_id=?2 OR book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
        params![principal, book, at.div_euclid(HOUR)],
        |r| r.get(0),
    )?;
    Ok(words.saturating_mul(LETTERS_A_WORD))
}

pub fn read_again(db: &Connection, principal: &str, book: &str, since: Finish<'_>) -> Result<bool> {
    let known = since.place.map(|place| {
        db.query_row_cached(
            "SELECT rowid FROM reading_checkpoint_receipt WHERE principal_id=? AND operation_id=?",
            [principal, place],
            |r| r.get(0),
        )
        .optional()
    });
    let after = known.transpose()?.flatten().unwrap_or(0);
    let timed = timed(db, principal, book, since.at)?;
    for edition in editions(db, book)? {
        let laid = laid(db, &edition)?;
        let read = timed.max(turned(db, principal, &edition, &laid, after)?);
        if laid.letters > 0 && read.saturating_mul(2) >= laid.letters {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_turning_pages_moves_a_reader_forward() {
        let far = |places: &[i64]| gone_forward(places.iter().copied(), 5_000);
        assert_eq!(far(&[]), 0);
        assert_eq!(far(&[90_000]), 0);
        assert_eq!(far(&[0, 2_000, 4_000, 3_000, 5_000]), 6_000);
        assert_eq!(far(&[0, 80_000, 82_000]), 2_000);
        assert_eq!(far(&[90_000, 0, 1_500]), 1_500);
    }
}
