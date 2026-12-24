mod service;

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, ToSql, params};
use wordperch_content::cover::{Owner, RULES_VERSION, Verdict, borrowed};
use wordperch_library_api::catalog::query::View;
pub use wordperch_library_api::cover_checks::{CoverState, Due, Seen};
use wordperch_store::CachedReads as _;

use crate::catalog::query::{JOINED, view_visible};

const ASK_AGAIN_SECONDS: i64 = 7 * 86_400;

fn unchecked(view: &View) -> String {
    format!(
        "{JOINED} LEFT JOIN cover_check c ON c.copy_id=b.copy_id WHERE {} AND (c.copy_id IS NULL OR c.rules<>?1
             OR c.library_changed_at<>s.changed_at OR (c.verdict='none' AND c.checked_at<?2))",
        view_visible(view)
    )
}

fn due_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Due> {
    Ok(Due {
        copy: row.get(0)?,
        series: row.get(1)?,
        chapter: row.get(2)?,
        changed: row.get(3)?,
    })
}

pub fn due(db: &Connection, view: &View, after: Option<&str>, limit: usize, now: i64) -> rusqlite::Result<Vec<Due>> {
    let sql = format!(
        "SELECT b.copy_id, b.upstream_series, b.upstream_chapter, s.changed_at {} AND b.copy_id>?3
         ORDER BY b.copy_id LIMIT ?4",
        unchecked(view)
    );
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    db.prepare_cached(&sql)?
        .query_map(
            params![RULES_VERSION, now - ASK_AGAIN_SECONDS, after.unwrap_or_default(), limit],
            due_row,
        )?
        .collect()
}

pub fn due_count(db: &Connection, view: &View, now: i64) -> rusqlite::Result<usize> {
    let sql = format!("SELECT count(*) {}", unchecked(view));
    let found: i64 = db.query_row_cached(&sql, params![RULES_VERSION, now - ASK_AGAIN_SECONDS], |row| row.get(0))?;
    Ok(usize::try_from(found).unwrap_or_default())
}

pub fn ever_seen(db: &Connection, view: &View) -> rusqlite::Result<bool> {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 {JOINED} JOIN cover_check c ON c.copy_id=b.copy_id
             WHERE {} AND c.digest IS NOT NULL)",
        view_visible(view)
    );
    db.query_row_cached(&sql, [], |row| row.get(0))
}

pub fn keep(db: &Connection, book: &Due, seen: Option<&Seen>, now: i64) -> rusqlite::Result<()> {
    let checked = seen.and_then(|seen| seen.checked.as_ref());
    let verdict = match (seen, checked) {
        (None, _) => "none",
        (Some(_), None) => Verdict::Cover.name(),
        (Some(_), Some(checked)) => checked.verdict.name(),
    };
    db.prepare_cached(
        "INSERT INTO cover_check(copy_id,verdict,digest,print,rules,library_changed_at,checked_at)
         SELECT id,?2,?3,?4,?5,?6,?7 FROM library_copy WHERE id=?1
         ON CONFLICT(copy_id) DO UPDATE SET verdict=excluded.verdict, digest=excluded.digest, print=excluded.print,
             rules=excluded.rules, library_changed_at=excluded.library_changed_at, checked_at=excluded.checked_at,
             borrowed=CASE WHEN digest IS excluded.digest THEN borrowed ELSE 0 END",
    )?
    .execute(params![
        book.copy,
        verdict,
        seen.map(|seen| &seen.digest),
        checked.map(|checked| &checked.print),
        RULES_VERSION,
        book.changed,
        now
    ])?;
    Ok(())
}

pub fn replaced_file(db: &Connection, copy: &str, digest: &[u8]) -> rusqlite::Result<Option<Due>> {
    db.query_row_cached(
        "SELECT b.copy_id, b.upstream_series, b.upstream_chapter, s.changed_at FROM cover_check c
         JOIN catalog_book b ON b.copy_id=c.copy_id
         JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         WHERE c.copy_id=?1 AND c.digest IS NOT ?2",
        params![copy, digest],
        due_row,
    )
    .optional()
}

struct Printed {
    copy: String,
    was: bool,
    print: Vec<u8>,
    author: String,
    series: Option<String>,
}

pub fn find_borrowed(db: &Connection) -> rusqlite::Result<usize> {
    let printed: Vec<Printed> = db
        .prepare_cached(
            "SELECT c.copy_id, c.borrowed, c.print,
                 coalesce((SELECT w.name FROM catalog_writer w WHERE w.connection_id=b.connection_id
                     AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
                     ORDER BY w.position LIMIT 1), ''),
                 CASE WHEN s.book_count>1 THEN s.name END
             FROM cover_check c JOIN catalog_book b ON b.copy_id=c.copy_id
             JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
             WHERE c.print IS NOT NULL ORDER BY c.copy_id",
        )?
        .query_map([], |row| {
            Ok(Printed {
                copy: row.get(0)?,
                was: row.get(1)?,
                print: row.get(2)?,
                author: row.get(3)?,
                series: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let owners: Vec<Owner<'_>> = printed
        .iter()
        .map(|book| Owner {
            print: &book.print,
            author: &book.author,
            series: book.series.as_deref(),
        })
        .collect();
    let mut change = db.prepare_cached("UPDATE cover_check SET borrowed=?2 WHERE copy_id=?1")?;
    let mut changed = 0;
    for (book, is) in printed.iter().zip(borrowed(&owners)) {
        if book.was != is {
            changed += change.execute(params![book.copy, is])?;
        }
    }
    Ok(changed)
}

pub fn cover_states(db: &Connection, principal: &str, books: &[&str]) -> rusqlite::Result<HashMap<String, CoverState>> {
    let asked = serde_json::to_string(books).unwrap_or_default();
    let args: [&dyn ToSql; 2] = [&asked, &principal];
    let mut statement = db.prepare_cached(
        "SELECT b.book_id,
             MIN(CASE WHEN c.verdict='none' THEN 2 WHEN c.borrowed=1 OR c.verdict IN ('printed_page','blank') THEN 1
                 ELSE 0 END) AS fault,
             EXISTS (SELECT 1 FROM reader_original_cover o WHERE o.principal_id=?2 AND o.book_id=b.book_id)
         FROM json_each(?1) wanted JOIN catalog_book b ON b.book_id=wanted.value
         LEFT JOIN cover_check c ON c.copy_id=b.copy_id GROUP BY b.book_id HAVING fault>0",
    )?;
    statement
        .query_map(args.as_slice(), |row| {
            let state = match (row.get::<_, i64>(1)?, row.get(2)?) {
                (1, true) => CoverState::Original,
                (1, false) => CoverState::Replaced,
                _ => CoverState::None,
            };
            Ok((row.get(0)?, state))
        })?
        .collect()
}

pub fn choose_cover(db: &Connection, principal: &str, book: &str, original: bool, now: i64) -> rusqlite::Result<()> {
    if original {
        db.execute(
            "INSERT INTO reader_original_cover(principal_id,book_id,at) VALUES(?,?,?)
             ON CONFLICT(principal_id,book_id) DO NOTHING",
            params![principal, book, now],
        )?;
    } else {
        db.execute(
            "DELETE FROM reader_original_cover WHERE principal_id=? AND book_id=?",
            [principal, book],
        )?;
    }
    Ok(())
}
