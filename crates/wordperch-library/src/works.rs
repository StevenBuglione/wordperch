//! What the owner sees and decides about books that may be one work in several libraries (Kotlin
//! `library/WorkMatches.kt`): the automatic links, likely pairs, and every decision. This splits an automatic link
//! and records or reverses a decision.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};

use crate::matching::{self, Entry, utf16_cmp};

/// One library's entry for a work, as the owner reads it.
#[derive(Debug, Clone, Serialize)]
pub struct MatchBook {
    pub work: String,
    pub title: String,
    pub library: String,
    pub writers: Vec<String>,
}

/// Two works that may be one book, and why.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub a: MatchBook,
    pub b: MatchBook,
    pub reason: &'static str,
    pub same_library: bool,
}

/// A copy that joined another library's work by itself.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoLink {
    pub work: String,
    pub copy: String,
    pub title: String,
    pub library: String,
    pub joined: String,
    pub link: String,
    pub linked_at: i64,
}

/// The owner's answer about two works. A null `decided_by` is the owner's own.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub a: MatchBook,
    pub b: MatchBook,
    pub decision: String,
    pub decided_by: Option<String>,
    pub decided_at: i64,
}

/// `GET /api/v2/admin/works/matches`.
#[derive(Debug, Serialize)]
pub struct Matches {
    pub suggestions: Vec<Suggestion>,
    pub links: Vec<AutoLink>,
    pub decisions: Vec<Decision>,
}

struct Row {
    work: String,
    title: String,
    isbn: Option<String>,
    connection: String,
    writers: Vec<String>,
}

/// Every entry of the catalog, one per copy, with its writers' names.
fn rows(db: &Connection) -> rusqlite::Result<Vec<Row>> {
    let mut writers: HashMap<(String, String, String), Vec<String>> = HashMap::new();
    let mut query = db.prepare(
        "SELECT connection_id, upstream_series, upstream_chapter, name FROM catalog_writer ORDER BY position",
    )?;
    let mut found = query.query([])?;
    while let Some(r) = found.next()? {
        writers
            .entry((r.get(0)?, r.get(1)?, r.get(2)?))
            .or_default()
            .push(r.get(3)?);
    }
    let mut query = db.prepare(
        "SELECT book_id, title, isbn, connection_id, upstream_series, upstream_chapter FROM catalog_book ORDER BY rowid",
    )?;
    let rows = query.query_map([], |r| {
        let key: (String, String, String) = (r.get(3)?, r.get(4)?, r.get(5)?);
        Ok(Row {
            work: r.get(0)?,
            title: r.get(1)?,
            isbn: r.get(2)?,
            writers: writers.get(&key).cloned().unwrap_or_default(),
            connection: key.0,
        })
    })?;
    rows.collect()
}

/// The owner's view, each library named as in `names` (by connection, in the owner's order).
pub fn matches(db: &Connection, names: &[(String, String)]) -> rusqlite::Result<Matches> {
    let all = rows(db)?;
    let name_of = |connection: &str| -> String {
        names
            .iter()
            .find(|(c, _)| c == connection)
            .map_or_else(|| connection.to_owned(), |(_, n)| n.clone())
    };
    // A work reads as its first entry: the first library's in the owner's order (a stable sort, as Kotlin's).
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
    let mut libraries: HashMap<&str, HashSet<&str>> = HashMap::new();
    for row in &all {
        libraries.entry(&row.work).or_default().insert(&row.connection);
    }
    let book = |work: &str| -> MatchBook {
        seen.get(work).map_or_else(
            || MatchBook {
                work: work.to_owned(),
                title: String::new(),
                library: String::new(),
                writers: Vec::new(),
            },
            |&at| {
                let row = first[at];
                MatchBook {
                    work: work.to_owned(),
                    title: row.title.clone(),
                    library: name_of(&row.connection),
                    writers: row.writers.clone(),
                }
            },
        )
    };
    // The library a copy joined: the work's first library in the owner's order other than the copy's own.
    let joined_to = |work: &str, connection: &str| -> String {
        ordered
            .iter()
            .find(|r| r.work == work && r.connection != connection)
            .map_or_else(|| book(work).library, |r| name_of(&r.connection))
    };
    let decisions = decided(db, &book)?;
    let settled: HashSet<(String, String)> = decisions.iter().map(|d| (d.a.work.clone(), d.b.work.clone())).collect();
    let mut query = db.prepare(
        "SELECT DISTINCT a.series_id, b.series_id FROM reading_edition a JOIN reading_edition b
         ON b.source_sha256=a.source_sha256 AND b.text_version=a.text_version AND b.series_id>a.series_id",
    )?;
    let same_file: Vec<(String, String)> = query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let entries: Vec<Entry> = first
        .iter()
        .map(|r| Entry {
            work: r.work.clone(),
            title: r.title.clone(),
            isbn: r.isbn.clone(),
            writers: r.writers.clone(),
        })
        .collect();
    let suggestions = matching::pairs(&entries, &settled, &same_file)
        .into_iter()
        .map(|p| {
            let (a, b) = (libraries.get(p.a.as_str()), libraries.get(p.b.as_str()));
            let same_library = a.is_some_and(|a| a.len() == 1) && a == b;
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

fn decided(db: &Connection, book: &dyn Fn(&str) -> MatchBook) -> rusqlite::Result<Vec<Decision>> {
    let mut query = db.prepare(
        "SELECT work_a, work_b, decision, decided_by, decided_at FROM work_link_decision ORDER BY decided_at DESC",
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
    let mut query = db.prepare(
        "SELECT c.work_id, c.id, c.connection_id, c.link, c.linked_at, b.title FROM library_copy c
         JOIN catalog_book b ON b.copy_id=c.id WHERE c.link IN ('identifier', 'hash') ORDER BY c.linked_at DESC",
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

/// Splits copy `copy` out of work `work` into a work of its own, and records that the two are different books. Only a
/// copy that joined by itself can be split. Returns the new work, which takes the copy's ID.
pub fn split(db: &Connection, work: &str, copy: &str, now: i64) -> Result<String> {
    let link: Option<String> = db
        .query_row(
            "SELECT link FROM library_copy WHERE id=? AND work_id=?",
            params![copy, work],
            |r| r.get(0),
        )
        .optional()?;
    let link = link.ok_or(Error::Failure("copy_not_found"))?;
    if link != "identifier" && link != "hash" {
        return Err(Error::Failure("copy_not_linked"));
    }
    db.execute("INSERT INTO library_series(id) VALUES(?)", [copy])?;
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

/// Records the owner's answer about works `a` and `b`, replacing any earlier one.
pub fn decide(db: &Connection, a: &str, b: &str, decision: &str, now: i64) -> rusqlite::Result<()> {
    let (low, high) = ordered(a, b);
    db.execute(
        "INSERT INTO work_link_decision(work_a, work_b, decision, decided_by, decided_at) VALUES(?,?,?,NULL,?)
         ON CONFLICT(work_a, work_b) DO UPDATE SET decision=excluded.decision, decided_by=NULL, decided_at=excluded.decided_at",
        params![low, high, decision, now],
    )?;
    Ok(())
}

/// The owner's "different books" for `a` and `b`: both must be works (404 `book_not_found`).
pub fn decide_different(db: &Connection, a: &str, b: &str, now: i64) -> Result<()> {
    let known: i64 = db.query_row(
        "SELECT count(*) FROM library_series WHERE id IN (?, ?)",
        params![a, b],
        |r| r.get(0),
    )?;
    if known != 2 {
        return Err(Error::Failure("book_not_found"));
    }
    Ok(decide(db, a, b, "different", now)?)
}

/// Takes back the decision about works `a` and `b`, so the pair may be suggested again.
pub fn reverse(db: &Connection, a: &str, b: &str) -> Result<()> {
    let (low, high) = ordered(a, b);
    let removed = db.execute(
        "DELETE FROM work_link_decision WHERE work_a=? AND work_b=?",
        params![low, high],
    )?;
    if removed == 0 {
        return Err(Error::Failure("decision_not_found"));
    }
    Ok(())
}
