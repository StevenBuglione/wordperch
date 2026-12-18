//! Where a reader is in each book they have started (Kotlin `Library.readingStates`, with `loadEditionSummaries`,
//! `readingPosition` and `sectionWords` from `display/DisplayCinema.kt`): WordPerch's own reading first, then their
//! progress in Kavita's reader, so a book finished there is finished here too; a book they marked finished is.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_domain::java;

/// A reader's place in one book (`BookState`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookState {
    pub status: &'static str,
    pub percent: i32,
    /// Larger is more recent: the last saved position's receipt order.
    pub recency: i64,
}

/// What the reader's newest edition of a book says (`EditionSummary`).
#[derive(Debug, Clone)]
pub struct Summary {
    pub edition: String,
    pub author: Option<String>,
    /// The saved place's section, when the reader saved one.
    pub href: Option<String>,
    pub percent: i32,
    pub checkpoint: bool,
    pub position: Position,
    pub recency: i64,
    /// The saved place's offset in `href`, and when it was saved (0 for none, or one saved before times were kept).
    pub offset: i32,
    pub saved_at: i64,
}

/// Sections shorter than this are front or back matter, not chapters (`CHAPTER_MIN_CHARS`).
pub const CHAPTER_MIN_CHARS: i64 = 1000;

/// Reading time at a steady pace of about 250 words a minute (`minutesFor`).
pub fn minutes_for(chars: i64) -> i32 {
    i32::try_from((chars + 1499) / 1500).unwrap_or(i32::MAX)
}

/// One section of an edition as `sectionWords` measures it: its length in characters and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionWords {
    pub href: String,
    pub length: i64,
    pub words: i64,
}

/// Each section's href, length and words, in spine order (`sectionWords`). A word is counted at each space, line
/// break or tab after the first, as SQLite counts it.
pub fn section_words(db: &Connection, edition: &str) -> rusqlite::Result<Vec<SectionWords>> {
    db.prepare(
        "SELECT href, LENGTH(text),
        CASE WHEN LENGTH(t) = 0 THEN 0 ELSE 1 + LENGTH(t) - LENGTH(REPLACE(REPLACE(REPLACE(t, ' ', ''), char(10), ''), char(9), '')) END
        FROM (SELECT href, text, TRIM(text, ' ' || char(9) || char(10) || char(13)) AS t, rowid AS r FROM reading_resource WHERE edition_id=?)
        ORDER BY r",
    )?
    .query_map([edition], |r| {
        Ok(SectionWords {
            href: r.get(0)?,
            length: r.get::<_, Option<i64>>(1)?.unwrap_or(0).max(0),
            words: r.get::<_, Option<i64>>(2)?.unwrap_or(0).max(0),
        })
    })?
    .collect()
}

/// Where a place sits in an edition (`ReadingPosition`): percent, chapter, and time and words left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub percent: i32,
    pub chapter: Option<i32>,
    pub chapters: i32,
    pub minutes_left: i32,
    pub minutes: i32,
    pub words_left: i32,
    pub words: i32,
}

/// Kotlin's `Long.toInt()`: the low 32 bits.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin's Long.toInt")]
const fn int(value: i64) -> i32 {
    value as i32
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `readingPosition`: where `href` at `offset` sits in `edition`. A place in no section of it is the start.
pub fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
    Ok(position_in(&section_words(db, edition)?, href, offset))
}

/// [`position`] over sections already read.
pub fn position_in(sections: &[SectionWords], href: Option<&str>, offset: i32) -> Position {
    let total: i64 = sections.iter().map(|s| s.length).sum();
    let words: i64 = sections.iter().map(|s| s.words).sum();
    let chapters = count(sections.iter().filter(|s| s.length >= CHAPTER_MIN_CHARS).count());
    let Some(href) = href.filter(|h| sections.iter().any(|s| s.href == *h)) else {
        return Position {
            percent: 0,
            chapter: None,
            chapters,
            minutes_left: minutes_for(total),
            minutes: minutes_for(total),
            words_left: int(words),
            words: int(words),
        };
    };
    let (mut read, mut words_read, mut chapter) = (0_i64, 0_i64, 0_i32);
    for section in sections {
        if section.length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if section.href == href {
            let into = i64::from(offset).clamp(0, section.length);
            read += into;
            if section.length > 0 {
                words_read += section.words * into / section.length;
            }
            break;
        }
        read += section.length;
        words_read += section.words;
    }
    // A scanned PDF has pages but no text: how far in is how many of its pages come before this one (#124).
    let percent = if total <= 0 {
        let index = sections.iter().position(|s| s.href == href).unwrap_or(0);
        count(index * 100 / sections.len())
    } else {
        int(read * 100 / total).clamp(0, 100)
    };
    Position {
        percent,
        chapter: Some(chapter.max(1)),
        chapters,
        minutes_left: minutes_for(total - read),
        minutes: minutes_for(total),
        words_left: int(words - words_read).max(0),
        words: int(words),
    }
}

/// The first creator in an edition's metadata, as Kotlin's lenient JSON reads it.
fn first_creator(fields: Option<&str>) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(fields?).ok()?;
    match value.get("creators")?.as_array()?.first()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// An edition with its metadata, and where the reader is in it.
type Edition = (String, Option<String>, Option<String>, Option<i32>, Option<i64>);

/// For each of `books`, the reader's edition with a saved place, else the newest (`loadEditionSummaries`).
pub fn summaries(db: &Connection, principal: &str, books: &[String]) -> rusqlite::Result<HashMap<String, Summary>> {
    let mut out = HashMap::new();
    for book in books {
        let edition: Option<Edition> = db
            .query_row(
                "
            SELECT e.id, m.fields, c.href, c.utf16_offset, c.saved_at
            FROM reading_edition e
            LEFT JOIN edition_metadata m ON m.edition_id = e.id
            LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
            WHERE e.series_id = ?
            ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC, e.rowid DESC
            LIMIT 1
        ",
                params![principal, book],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((edition, fields, href, offset, saved_at)) = edition else {
            continue;
        };
        let offset = if href.is_some() { offset.unwrap_or(0) } else { 0 };
        let saved_at = if href.is_some() { saved_at.unwrap_or(0) } else { 0 };
        let position = position(db, &edition, href.as_deref(), offset)?;
        let recency = if href.is_none() {
            0
        } else {
            db.query_row(
                "SELECT COALESCE(MAX(rowid), 0) FROM reading_checkpoint_receipt WHERE principal_id = ? AND edition_id = ?",
                params![principal, edition],
                |r| r.get(0),
            )?
        };
        out.insert(
            book.clone(),
            Summary {
                author: first_creator(fields.as_deref()),
                percent: position.percent,
                checkpoint: href.is_some(),
                position,
                recency,
                edition,
                href,
                offset,
                saved_at,
            },
        );
    }
    Ok(out)
}

/// The reader's progress in Kavita's own reader, by book: pages read and the book's pages (`Catalog.kavitaProgress`).
fn kavita_progress(db: &Connection, principal: &str, connection: &str) -> rusqlite::Result<Vec<(String, i64, i64)>> {
    db.prepare(
        "
            SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p
            JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.connection_id=? AND p.pages_read > 0
        ",
    )?
    .query_map(params![principal, connection], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
    .collect()
}

/// Where the reader is in every book they have started (`readingStates`).
pub fn reading_states(
    db: &Connection,
    principal: &str,
    connection: &str,
) -> rusqlite::Result<HashMap<String, BookState>> {
    reading_states_ordered(db, principal, connection).map(|(states, _)| states)
}

/// The books of `states` the reader has started, most recent first, the rest in `order`
/// (`states.filterValues { it.status != "unread" }.entries.sortedByDescending { it.value.recency }`).
pub fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String> {
    let mut started: Vec<(&String, i64)> = order
        .iter()
        .filter_map(|id| Some((id, states.get(id).filter(|s| s.status != "unread")?.recency)))
        .collect();
    started.sort_by_key(|(_, recency)| std::cmp::Reverse(*recency));
    started.into_iter().map(|(id, _)| id.clone()).collect()
}

/// [`reading_states`], with the books in the order Kotlin's `HashMap` of them iterates: by bucket, and within one
/// where each book was first put, Kavita's progress first, then the reader's editions, then the books they marked
/// finished.
pub fn reading_states_ordered(
    db: &Connection,
    principal: &str,
    connection: &str,
) -> rusqlite::Result<(HashMap<String, BookState>, Vec<String>)> {
    let mut put: Vec<String> = Vec::new();
    let started: Vec<String> = db
        .prepare(
            "
            SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id = c.edition_id WHERE c.principal_id = ?
        ",
        )?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let summaries = summaries(db, principal, &started)?;
    let mut states = HashMap::new();
    // A map keeps the last row for a book listed twice, as Kotlin's `buildMap` does.
    let mut progress: HashMap<String, (i64, i64)> = HashMap::new();
    let mut listed: Vec<String> = Vec::new();
    for (id, read, pages) in kavita_progress(db, principal, connection)? {
        if progress.insert(id.clone(), (read, pages)).is_none() {
            listed.push(id);
        }
    }
    for id in listed {
        let Some(&(read, pages)) = progress.get(&id) else {
            continue;
        };
        if pages <= 0 {
            continue;
        }
        put.push(id.clone());
        let percent = i32::try_from((read.wrapping_mul(100) / pages).clamp(0, 100)).unwrap_or(0);
        let label = if read >= pages { "finished" } else { "reading" };
        states.insert(
            id,
            BookState {
                status: label,
                percent,
                recency: 0,
            },
        );
    }
    for id in started {
        let Some(summary) = summaries.get(&id).filter(|s| s.checkpoint) else {
            continue;
        };
        put.push(id.clone());
        let label = if summary.percent >= 99 { "finished" } else { "reading" };
        states.insert(
            id,
            BookState {
                status: label,
                percent: summary.percent,
                recency: summary.recency,
            },
        );
    }
    let finished: Vec<String> = db
        .prepare("SELECT book_id FROM reader_book_mark WHERE principal_id=? AND mark=? ORDER BY at DESC")?
        .query_map(params![principal, "finished"], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in finished {
        put.push(id.clone());
        let recency = states.get(&id).map_or(0, |s| s.recency);
        states.insert(
            id,
            BookState {
                status: "finished",
                percent: 100,
                recency,
            },
        );
    }
    Ok((states, java::hash_set_order(put)))
}
