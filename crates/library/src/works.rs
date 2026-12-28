mod group;
mod service;
pub(crate) use group::{canonical, joined_by_others, private, put_together, take_apart};

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_store::{Error, Result};

use crate::matching::{self, Entry, Pair, utf16_cmp};
pub use wordperch_library_api::works::{AutoLink, Decision, MatchBook, Matches, Suggestion};

struct Row {
    work: String,
    title: String,
    isbn: Option<String>,
    connection: String,
    writers: Vec<String>,
    recorded: bool,
}

fn rows(db: &Connection) -> rusqlite::Result<Vec<Row>> {
    let mut writers: HashMap<(String, String, String), Vec<String>> = HashMap::new();
    let mut query = db.prepare_cached(
        "SELECT connection_id, upstream_series, upstream_chapter, name FROM catalog_writer ORDER BY position",
    )?;
    let mut found = query.query([])?;
    while let Some(r) = found.next()? {
        writers
            .entry((r.get(0)?, r.get(1)?, r.get(2)?))
            .or_default()
            .push(r.get(3)?);
    }
    let mut query = db.prepare_cached(
        "SELECT c.work_id, b.title, b.isbn, b.connection_id, b.upstream_series,b.upstream_chapter,b.recorded,
            (SELECT s.library_id FROM catalog_series s WHERE b.connection_id='native-folders'
                AND s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series)
         FROM catalog_book b JOIN library_copy c ON c.id=b.copy_id
         WHERE NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.id=c.id) ORDER BY b.rowid",
    )?;
    let rows = query.query_map([], |r| {
        let key: (String, String, String) = (r.get(3)?, r.get(4)?, r.get(5)?);
        Ok(Row {
            work: r.get(0)?,
            title: r.get(1)?,
            isbn: r.get(2)?,
            writers: writers.get(&key).cloned().unwrap_or_default(),
            recorded: r.get(6)?,
            connection: r.get::<_, Option<String>>(7)?.unwrap_or(key.0),
        })
    })?;
    rows.collect()
}

pub fn matches(db: &Connection, names: &[(String, String)], gone: &str) -> rusqlite::Result<Matches> {
    let all = rows(db)?;
    let name_of = |connection: &str| -> String {
        names
            .iter()
            .find(|(c, _)| c == connection)
            .map_or_else(|| gone.to_owned(), |(_, n)| n.clone())
    };
    let rank = |connection: &str| names.iter().position(|(c, _)| c == connection).unwrap_or(usize::MAX);
    let mut ordered: Vec<&Row> = all.iter().collect();
    ordered.sort_by_key(|row| rank(&row.connection));
    let mut first: Vec<&Row> = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for row in &ordered {
        seen.entry(row.work.as_str()).or_insert_with(|| {
            first.push(row);
            first.len() - 1
        });
    }
    let texts = with_text(&all);
    let mut libraries: HashMap<&str, HashSet<&str>> = HashMap::new();
    for row in &all {
        libraries.entry(&row.work).or_default().insert(&row.connection);
    }
    let book = |work: &str| -> MatchBook {
        seen.get(work).and_then(|&at| first.get(at)).map_or_else(
            || MatchBook {
                work: work.to_owned(),
                title: String::new(),
                library: String::new(),
                writers: Vec::new(),
                recording: false,
            },
            |row| MatchBook {
                work: work.to_owned(),
                title: row.title.clone(),
                library: name_of(&row.connection),
                writers: row.writers.clone(),
                recording: !texts.contains(work),
            },
        )
    };
    let joined_to = |work: &str, connection: &str| -> String {
        ordered
            .iter()
            .find(|r| r.work == work && r.connection != connection)
            .map_or_else(|| book(work).library, |r| name_of(&r.connection))
    };
    let decisions = decided(db, &book)?;
    let settled: HashSet<(String, String)> = decisions.iter().map(|d| (d.a.work.clone(), d.b.work.clone())).collect();
    let same_file = same_files(db)?;
    let entries: Vec<Entry> = first
        .iter()
        .map(|r| Entry {
            work: r.work.clone(),
            title: r.title.clone(),
            isbn: r.isbn.clone(),
            writers: r.writers.clone(),
        })
        .collect();
    let suggestions = still_open(db, matching::pairs(&entries, &settled, &same_file), &settled)?
        .into_iter()
        .map(|p| {
            let (a, b) = (libraries.get(p.a.as_str()), libraries.get(p.b.as_str()));
            let one_is_text = texts.contains(p.a.as_str()) != texts.contains(p.b.as_str());
            let same_library = !one_is_text && a.is_some_and(|a| a.len() == 1) && a == b;
            Suggestion {
                a: book(&p.a),
                b: book(&p.b),
                reason: p.confidence.reason(),
                same_library,
            }
        })
        .collect();
    let links = auto_links(db, &name_of, &joined_to)?;
    Ok(Matches {
        suggestions,
        links,
        decisions,
    })
}

fn still_open(db: &Connection, pairs: Vec<Pair>, settled: &HashSet<(String, String)>) -> rusqlite::Result<Vec<Pair>> {
    let books = |a: &str, b: &str| -> rusqlite::Result<(String, String)> {
        let (a, b) = (canonical(db, a)?, canonical(db, b)?);
        Ok(if utf16_cmp(&a, &b) == Ordering::Less {
            (a, b)
        } else {
            (b, a)
        })
    };
    let mut answered = settled
        .iter()
        .map(|(a, b)| books(a, b))
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    let mut open = Vec::new();
    for pair in pairs {
        let (a, b) = books(&pair.a, &pair.b)?;
        if a == b || !answered.insert((a.clone(), b.clone())) || group::refused(db, &a, &b)? {
            continue;
        }
        open.push(Pair { a, b, ..pair });
    }
    Ok(open)
}

fn with_text(rows: &[Row]) -> HashSet<&str> {
    rows.iter()
        .filter(|row| !row.recorded)
        .map(|row| row.work.as_str())
        .collect()
}

fn same_files(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    let mut query = db.prepare_cached(
        "SELECT DISTINCT a.series_id, b.series_id FROM reading_edition a JOIN reading_edition b
         ON b.source_sha256=a.source_sha256 AND b.text_version=a.text_version AND b.series_id>a.series_id
         WHERE NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.work_id IN (a.series_id,b.series_id))",
    )?;
    query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()
}

fn decided(db: &Connection, book: &dyn Fn(&str) -> MatchBook) -> rusqlite::Result<Vec<Decision>> {
    let mut query = db.prepare_cached(
        "SELECT work_a, work_b, decision, decided_by, decided_at FROM work_link_decision
         WHERE NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.work_id IN (work_a,work_b)) ORDER BY decided_at DESC",
    )?;
    let rows = query.query_map([], |r| {
        let (a, b): (String, String) = (r.get(0)?, r.get(1)?);
        Ok(Decision {
            a: book(&a),
            b: book(&b),
            decision: r.get(2)?,
            decided_by: r.get(3)?,
            decided_at: r.get(4)?,
        })
    })?;
    rows.collect()
}

fn auto_links(
    db: &Connection,
    name_of: &dyn Fn(&str) -> String,
    joined_to: &dyn Fn(&str, &str) -> String,
) -> rusqlite::Result<Vec<AutoLink>> {
    let mut query = db.prepare_cached(
        "SELECT b.book_id, c.id, COALESCE((SELECT s.library_id FROM catalog_series s
                WHERE c.connection_id='native-folders' AND s.connection_id=c.connection_id
                    AND s.upstream_id=c.upstream_series), c.connection_id), c.link, c.linked_at, b.title FROM library_copy c
         JOIN catalog_book b ON b.copy_id=c.id WHERE c.link IN ('identifier', 'hash')
         AND NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.id=c.id) ORDER BY c.linked_at DESC",
    )?;
    let rows = query.query_map([], |r| {
        let (work, connection): (String, String) = (r.get(0)?, r.get(2)?);
        Ok(AutoLink {
            copy: r.get(1)?,
            title: r.get(5)?,
            library: name_of(&connection),
            joined: joined_to(&work, &connection),
            link: r.get(3)?,
            linked_at: r.get(4)?,
            work,
        })
    })?;
    rows.collect()
}

pub fn split(db: &Connection, work: &str, copy: &str, now: i64) -> Result<String> {
    let link: Option<String> = db
        .query_row_cached(
            "SELECT link FROM library_copy c JOIN catalog_book b ON b.copy_id=c.id WHERE c.id=? AND b.book_id=?",
            params![copy, work],
            |r| r.get(0),
        )
        .optional()?;
    let link = link.ok_or(Error::Failure("copy_not_found"))?;
    if link != "identifier" && link != "hash" {
        return Err(Error::Failure("copy_not_linked"));
    }
    if link == "hash" {
        group::undo(db, work, copy)?;
    }
    db.execute("INSERT OR IGNORE INTO library_series(id) VALUES(?)", [copy])?;
    db.execute(
        "UPDATE library_copy SET work_id=?, link='origin', linked_at=? WHERE id=?",
        params![copy, now, copy],
    )?;
    db.execute("UPDATE catalog_book SET book_id=? WHERE copy_id=?", params![copy, copy])?;
    decide(db, work, copy, "different", now)?;
    Ok(copy.to_owned())
}

fn ordered<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if utf16_cmp(a, b) == Ordering::Less {
        (a, b)
    } else {
        (b, a)
    }
}

pub fn decide(db: &Connection, a: &str, b: &str, decision: &str, now: i64) -> rusqlite::Result<()> {
    let (low, high) = ordered(a, b);
    db.execute(
        "INSERT INTO work_link_decision(work_a, work_b, decision, decided_by, decided_at) VALUES(?,?,?,NULL,?)
         ON CONFLICT(work_a, work_b) DO UPDATE SET decision=excluded.decision, decided_by=NULL, decided_at=excluded.decided_at",
        params![low, high, decision, now],
    )?;
    Ok(())
}

pub fn decide_different(db: &Connection, a: &str, b: &str, now: i64) -> Result<()> {
    let known: i64 = db.query_row_cached(
        "SELECT count(*) FROM library_series WHERE id IN (?, ?)",
        params![a, b],
        |r| r.get(0),
    )?;
    if known != 2 {
        return Err(Error::Failure("book_not_found"));
    }
    group::undo(db, a, b)?;
    Ok(decide(db, a, b, "different", now)?)
}

pub fn reverse(db: &Connection, a: &str, b: &str) -> Result<()> {
    let (low, high) = ordered(a, b);
    group::undo(db, a, b)?;
    let removed = db.execute(
        "DELETE FROM work_link_decision WHERE work_a=? AND work_b=?",
        params![low, high],
    )?;
    if removed == 0 {
        return Err(Error::Failure("decision_not_found"));
    }
    Ok(())
}
