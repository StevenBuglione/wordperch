pub(crate) mod library_place;
mod measure;
mod service;

use std::collections::HashMap;
use std::sync::LazyLock;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::java;
use wordperch_core::numeric::Wrap;
use wordperch_library_api::catalog::query::View;
pub use wordperch_library_api::catalog::states::{
    BookState, CHAPTER_MIN_CHARS, LibraryProgress, LivePlace, Position, SectionWords, Summary,
};

use crate::catalog::query::opened_by;
use crate::recordings;

pub fn minutes_for(chars: i64) -> i32 {
    i32::try_from((chars + 1499) / 1500).unwrap_or(i32::MAX)
}

pub fn section_words(db: &Connection, edition: &str) -> rusqlite::Result<Vec<SectionWords>> {
    db.prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            let (length, words) = measure::measured(r.get_ref(1)?.as_bytes_or_null()?.unwrap_or_default());
            Ok(SectionWords {
                href: r.get(0)?,
                length,
                words,
            })
        })?
        .collect()
}

fn int(value: i64) -> i32 {
    value.wrap()
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
    Ok(position_in(&section_words(db, edition)?, href, offset))
}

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
            chapter_words_left: None,
        };
    };
    let (mut read, mut words_read, mut chapter) = (0_i64, 0_i64, 0_i32);
    let mut chapter_words = 0;
    for (at, section) in sections.iter().enumerate() {
        if section.length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if section.href == href {
            chapter_words = words_read + section.words;
            if chapter == 0 {
                chapter_words += to_the_first_chapters_end(sections.get(at + 1..).unwrap_or_default());
            }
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
    let percent = if total <= 0 {
        let index = sections.iter().position(|s| s.href == href).unwrap_or(0);
        count(index * 100 / sections.len())
    } else {
        int(read * 100 / total).clamp(i32::from(read > 0), 100)
    };
    Position {
        percent,
        chapter: Some(chapter.max(1)),
        chapters,
        minutes_left: minutes_for(total - read),
        minutes: minutes_for(total),
        words_left: int(words - words_read).max(0),
        words: int(words),
        chapter_words_left: (words > 0).then(|| int(chapter_words - words_read).max(0)),
    }
}

fn to_the_first_chapters_end(after: &[SectionWords]) -> i64 {
    after
        .iter()
        .position(|section| section.length >= CHAPTER_MIN_CHARS)
        .and_then(|first| after.get(..=first))
        .unwrap_or_default()
        .iter()
        .map(|section| section.words)
        .sum()
}

pub(crate) fn first_creator(fields: Option<&str>) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(fields?).ok()?;
    match value.get("creators")?.as_array()?.first()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Null | serde_json::Value::Array(_) | serde_json::Value::Object(_) => None,
    }
}

type Edition = (String, Option<String>, Option<String>, Option<i32>, Option<i64>);

pub fn summaries(db: &Connection, principal: &str, books: &[String]) -> rusqlite::Result<HashMap<String, Summary>> {
    let mut out = HashMap::new();
    for book in books {
        let edition: Option<Edition> = db
            .query_row_cached(
                "
            SELECT e.id, m.fields, c.href, c.utf16_offset, c.saved_at
            FROM reading_edition e
            LEFT JOIN edition_metadata m ON m.edition_id = e.id
            LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
            WHERE (e.series_id = ?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
            ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC,c.saved_at DESC,e.rowid DESC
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
            db.query_row_cached(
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

fn newest_edition(db: &Connection, book: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT e.id FROM reading_edition e
         WHERE (e.series_id = ?1 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?1))
         ORDER BY (e.text_version = 'wp-pdf-text-1'), e.rowid DESC LIMIT 1",
        [book],
        |r| r.get(0),
    )
    .optional()
}

fn library_state(
    db: &Connection,
    principal: &str,
    book: &str,
    kept: library_place::Kept,
) -> rusqlite::Result<BookState> {
    let edition = if library_place::opened_here(db, principal, book)? {
        newest_edition(db, book)?
    } else {
        None
    };
    let progress = library_place::located(db, edition.as_deref(), kept)?;
    Ok(BookState {
        status: if progress.finished { "finished" } else { "reading" },
        percent: progress.percent,
        recency: 0,
        started_in: progress.started_in(),
        estimate: progress.estimate(),
        words: progress.found.as_ref().and_then(|found| found.position.word_count()),
    })
}

pub fn reading_states(
    db: &Connection,
    principal: &str,
    within: Option<&View>,
) -> rusqlite::Result<HashMap<String, BookState>> {
    reading_states_ordered(db, principal, within).map(|(states, _)| states)
}

pub fn reading_state(
    db: &Connection,
    principal: &str,
    book: &str,
    within: Option<&View>,
) -> rusqlite::Result<Option<BookState>> {
    let known = known_state(db, principal, book, within)?;
    let finished = db
        .query_row_cached(
            "SELECT 1 FROM reader_book_mark WHERE principal_id=? AND mark=? AND book_id=?",
            params![principal, "finished", book],
            |_| Ok(()),
        )
        .optional()?;
    Ok(match finished {
        Some(()) => Some(BookState {
            status: "finished",
            percent: 100,
            recency: known.map_or(0, |state| state.recency),
            started_in: None,
            estimate: false,
            words: None,
        }),
        None => known,
    })
}

fn known_state(
    db: &Connection,
    principal: &str,
    book: &str,
    within: Option<&View>,
) -> rusqlite::Result<Option<BookState>> {
    let joined = db
        .query_row_cached("SELECT 1 FROM work_alias WHERE alias=?", [book], |_| Ok(()))
        .optional()?;
    if joined.is_some() {
        return Ok(None);
    }
    let started = db
        .query_row_cached(
            "SELECT 1 FROM reading_edition e JOIN reading_checkpoint c ON c.edition_id=e.id AND c.principal_id=?1 WHERE e.series_id=?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2) LIMIT 1",
            [principal, book],
            |_| Ok(()),
        )
        .optional()?;
    let summary = match started {
        Some(()) => summaries(db, principal, &[book.to_owned()])?.remove(book),
        None => None,
    };
    let summary = summary.filter(|summary| summary.checkpoint);
    let heard = recordings::heard_of(db, principal, book, within)?;
    if let Some(heard) = heard.filter(|heard| heard.saved_at >= summary.as_ref().map_or(0, |read| read.saved_at)) {
        return heard.state(db, principal).map(Some);
    }
    if let Some(summary) = summary {
        return Ok(Some(checkpoint_state(&summary)));
    }
    library_place::kept_of(db, principal, book, within)?
        .filter(library_place::Kept::has_pages)
        .map(|kept| library_state(db, principal, book, kept))
        .transpose()
}

fn checkpoint_state(summary: &Summary) -> BookState {
    BookState {
        status: if summary.percent >= 99 { "finished" } else { "reading" },
        percent: summary.percent,
        recency: summary.recency,
        started_in: None,
        estimate: false,
        words: summary.position.word_count(),
    }
}

static OPENED: LazyLock<String> = LazyLock::new(|| opened_sql(""));

fn opened_sql(opened: &str) -> String {
    format!(
        "SELECT book, max(at) AS last FROM (
             SELECT COALESCE(a.work_id, e.series_id) AS book, c.saved_at AS at
                 FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
                 LEFT JOIN work_alias a ON a.alias=e.series_id WHERE c.principal_id=?1
             UNION ALL SELECT book_id, opened_at FROM reader_open_edition WHERE principal_id=?1
             UNION ALL SELECT b.book_id, p.saved_at FROM audiobook_place p
                 CROSS JOIN audiobook_recording r ON r.id=p.recording_id
                 CROSS JOIN library_copy c ON c.connection_id='native-folders' AND c.upstream_chapter=r.audiobook_id
                 CROSS JOIN catalog_book b ON b.copy_id=c.id WHERE p.principal_id=?1{opened}
             UNION ALL SELECT b.book_id, unixepoch(substr(p.last_read_at, 1, 19))
                 FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
                     AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
                 WHERE p.principal_id=?1 AND p.pages_read>0{opened}
         ) GROUP BY book HAVING last > 0 ORDER BY last DESC, book"
    )
}

pub fn opened(db: &Connection, principal: &str, within: Option<&View>) -> rusqlite::Result<Vec<(String, i64)>> {
    let limited = within.map(|view| opened_sql(&opened_by(Some(view))));
    db.prepare_cached(limited.as_deref().unwrap_or(&OPENED))?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

pub fn started<S: std::hash::BuildHasher>(states: &HashMap<String, BookState, S>, order: &[String]) -> Vec<String> {
    let mut started: Vec<(&String, i64)> = order
        .iter()
        .filter_map(|id| Some((id, states.get(id).filter(|s| s.status != "unread")?.recency)))
        .collect();
    started.sort_by_key(|(_, recency)| std::cmp::Reverse(*recency));
    started.into_iter().map(|(id, _)| id.clone()).collect()
}

pub fn reading_states_ordered(
    db: &Connection,
    principal: &str,
    within: Option<&View>,
) -> rusqlite::Result<(HashMap<String, BookState>, Vec<String>)> {
    let mut put: Vec<String> = Vec::new();
    let started: Vec<String> = db
        .prepare_cached(
            "
            SELECT DISTINCT COALESCE(a.work_id,e.series_id) FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id LEFT JOIN work_alias a ON a.alias=e.series_id WHERE c.principal_id=?
        ",
        )?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let summaries = summaries(db, principal, &started)?;
    let mut states = HashMap::new();
    for (id, kept) in library_place::all_kept(db, principal, within)? {
        if !kept.has_pages() || summaries.get(&id).is_some_and(|s| s.checkpoint) {
            continue;
        }
        put.push(id.clone());
        let state = library_state(db, principal, &id, kept)?;
        states.insert(id, state);
    }
    for id in started {
        let Some(summary) = summaries.get(&id).filter(|s| s.checkpoint) else {
            continue;
        };
        put.push(id.clone());
        states.insert(id, checkpoint_state(summary));
    }
    let mut heard: Vec<_> = recordings::heard(db, principal, within)?.into_iter().collect();
    heard.sort_by(|(a, _), (b, _)| a.cmp(b));
    for (id, heard) in heard {
        let read = summaries.get(&id).filter(|read| read.checkpoint);
        if read.is_none_or(|read| heard.saved_at >= read.saved_at) {
            states.insert(id.clone(), heard.state(db, principal)?);
            put.push(id);
        }
    }
    let finished: Vec<String> = db
        .prepare_cached("SELECT book_id FROM reader_book_mark WHERE principal_id=? AND mark=? ORDER BY at DESC")?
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
                started_in: None,
                estimate: false,
                words: None,
            },
        );
    }
    Ok((states, java::hash_set_order(put)))
}

pub fn series_changed_at(db: &Connection, connection: &str, series: &str) -> rusqlite::Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT changed_at FROM catalog_series WHERE connection_id=? AND upstream_id=?",
            [connection, series],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Vec<SectionWords> {
        [
            ("title", 40, 8),
            ("one", 6000, 1000),
            ("two", 3000, 500),
            ("notes", 200, 30),
        ]
        .map(|(href, length, words)| SectionWords {
            href: href.to_owned(),
            length,
            words,
        })
        .into()
    }

    fn left(sections: &[SectionWords], href: Option<&str>, offset: i32) -> (Option<i32>, i32) {
        let at = position_in(sections, href, offset);
        (at.chapter_words_left, at.words_left)
    }

    #[test]
    fn the_words_left_end_with_the_chapter() {
        let book = book();
        assert_eq!(left(&book, Some("one"), 0), (Some(1000), 1530));
        assert_eq!(left(&book, Some("one"), 4500), (Some(250), 780));
        assert_eq!(left(&book, Some("one"), 6000), (Some(0), 530));
        assert_eq!(left(&book, Some("two"), 1500), (Some(250), 280));
        assert_eq!(left(&book, Some("notes"), 0), (Some(30), 30));
        assert_eq!(left(&book, Some("title"), 0), (Some(1008), 1538));
    }

    #[test]
    fn the_first_pages_of_a_long_book_count_as_started() {
        let long = [("one", 900_000, 150_000), ("two", 900_000, 150_000)].map(|(href, length, words)| SectionWords {
            href: href.to_owned(),
            length,
            words,
        });
        let percent = |href, offset| position_in(&long, href, offset).percent;
        assert_eq!(percent(None, 0), 0);
        assert_eq!(percent(Some("one"), 0), 0);
        assert_eq!(percent(Some("one"), 900), 1);
        assert_eq!(percent(Some("one"), 35_999), 1);
        assert_eq!(percent(Some("one"), 36_000), 2);
        assert_eq!(percent(Some("two"), 900_000), 100);
    }

    #[test]
    fn a_book_not_started_or_not_measured_has_no_chapter_left() {
        assert_eq!(left(&book(), None, 0).0, None);
        assert_eq!(left(&book(), Some("missing"), 0).0, None);
        let scan = [SectionWords {
            href: "page-1".to_owned(),
            length: 0,
            words: 0,
        }];
        assert_eq!(left(&scan, Some("page-1"), 0).0, None);
    }
}
