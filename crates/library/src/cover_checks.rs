mod service;

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_content::cover::{RULES_VERSION, Verdict};
use wordperch_library_api::catalog::query::View;
pub use wordperch_library_api::cover_checks::{CoverState, Cut, Due, Judged, Printed, Seen, Shown};
use wordperch_store::CachedReads as _;

use crate::catalog::query::{JOINED, view_visible};

const ASK_AGAIN_SECONDS: i64 = 7 * 86_400;

fn unchecked(view: &View) -> String {
    format!(
        "{JOINED} LEFT JOIN cover_check c ON c.copy_id=b.copy_id WHERE {} AND b.recorded=0 AND (c.copy_id IS NULL OR c.rules<>?1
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
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let sql = format!(
        "SELECT b.copy_id, b.upstream_series, b.upstream_chapter, s.changed_at {} AND b.copy_id>?3
         ORDER BY b.copy_id LIMIT {limit}",
        unchecked(view)
    );
    db.prepare_cached(&sql)?
        .query_map(
            params![RULES_VERSION, now - ASK_AGAIN_SECONDS, after.unwrap_or_default()],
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

pub fn perhaps_cut(db: &Connection, view: &View) -> rusqlite::Result<Vec<Cut>> {
    let sql = format!(
        "SELECT b.copy_id, b.book_id, b.upstream_series, b.upstream_chapter, b.only_chapter, c.digest, c.library_changed_at
         {JOINED} JOIN cover_check c ON c.copy_id=b.copy_id
         WHERE {} AND b.recorded=0 AND coalesce(b.format,'epub')='epub' AND c.verdict='cover' AND c.borrowed=0
             AND c.digest IS NOT NULL AND NOT EXISTS(SELECT 1 FROM own_cover o WHERE o.copy_id=b.copy_id)
         ORDER BY b.added_at DESC, b.copy_id",
        view_visible(view)
    );
    db.prepare_cached(&sql)?
        .query_map([], |row| {
            Ok(Cut {
                book: row.get(1)?,
                series: row.get(2)?,
                chapter: row.get(3)?,
                file: row.get(4)?,
                shown: Shown {
                    copy: row.get(0)?,
                    digest: row.get(5)?,
                    changed: row.get(6)?,
                },
            })
        })?
        .collect()
}

pub fn all_shown(db: &Connection) -> rusqlite::Result<Vec<Shown>> {
    db.prepare_cached("SELECT copy_id, digest, library_changed_at FROM cover_check WHERE digest IS NOT NULL")?
        .query_map([], |row| {
            Ok(Shown {
                copy: row.get(0)?,
                digest: row.get(1)?,
                changed: row.get(2)?,
            })
        })?
        .collect()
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
             borrowed=CASE WHEN excluded.print IS NULL THEN 0 ELSE borrowed END",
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

pub fn printed(db: &Connection) -> rusqlite::Result<Vec<Printed>> {
    db.prepare_cached(
        "SELECT c.copy_id, c.digest, c.print, c.borrowed,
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
            digest: row.get(1)?,
            print: row.get(2)?,
            borrowed: row.get(3)?,
            author: row.get(4)?,
            series: row.get(5)?,
        })
    })?
    .collect()
}

pub fn keep_borrowed(db: &Connection, judged: &[Judged]) -> rusqlite::Result<usize> {
    let mut change = db.prepare_cached("UPDATE cover_check SET borrowed=?3 WHERE copy_id=?1 AND digest=?2")?;
    let mut changed = 0;
    for book in judged {
        changed += change.execute(params![book.copy, book.digest, book.borrowed])?;
    }
    Ok(changed)
}

fn chosen(db: &Connection, principal: &str) -> rusqlite::Result<HashMap<String, bool>> {
    db.prepare_cached(
        "SELECT book_id,drawn FROM (
            SELECT b.book_id,o.version IS NULL drawn,o.chosen_at,o.copy_id,
                (SELECT p.owner_id FROM private_copy p WHERE p.id=o.copy_id) owner_id
            FROM own_cover o CROSS JOIN catalog_book b ON b.copy_id=o.copy_id)
         WHERE owner_id IS NULL OR owner_id=? ORDER BY owner_id IS NOT NULL,chosen_at,copy_id DESC",
    )?
    .query_map([principal], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

pub fn cover_states(db: &Connection, principal: &str, books: &[&str]) -> rusqlite::Result<HashMap<String, CoverState>> {
    let asked = serde_json::to_string(books).unwrap_or_default();
    let mut faults: Vec<(String, i64)> = Vec::new();
    let mut statement = db.prepare_cached(
        "SELECT b.book_id, CASE WHEN c.verdict='none' OR (b.recorded=1 AND EXISTS(SELECT 1 FROM library_copy l
             JOIN audiobook a ON a.id=l.upstream_chapter WHERE l.id=b.copy_id AND a.cover IS NULL)) THEN 2 WHEN c.borrowed=1 OR c.verdict IN ('printed_page','blank') THEN 1
             ELSE 0 END
         FROM json_each(?) wanted CROSS JOIN catalog_book b INDEXED BY catalog_book_work ON b.book_id=wanted.value
         LEFT JOIN cover_check c ON c.copy_id=b.copy_id",
    )?;
    let mut rows = statement.query([&asked])?;
    while let Some(row) = rows.next()? {
        let fault: i64 = row.get(1)?;
        let book = row.get_ref(0)?.as_str()?;
        match faults.last_mut() {
            Some((known, least)) if known == book => *least = fault.min(*least),
            _ => faults.push((book.to_owned(), fault)),
        }
    }
    let chosen = chosen(db, principal)?;
    let drawn: Vec<_> = books
        .iter()
        .filter(|book| chosen.get(**book) == Some(&true))
        .map(|book| ((*book).to_owned(), CoverState::None))
        .collect();
    faults.retain(|(book, fault)| *fault > 0 && !chosen.contains_key(book));
    if faults.is_empty() {
        return Ok(drawn.into_iter().collect());
    }
    let originals: HashSet<String> = db
        .prepare_cached("SELECT book_id FROM reader_original_cover WHERE principal_id=?")?
        .query_map([principal], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(faults
        .into_iter()
        .map(|(book, fault)| {
            let state = match fault {
                1 if originals.contains(&book) => CoverState::Original,
                1 => CoverState::Replaced,
                _ => CoverState::None,
            };
            (book, state)
        })
        .chain(drawn)
        .collect())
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
