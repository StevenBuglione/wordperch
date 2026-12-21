mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::numeric::Wrap;
use wordperch_core::utf16;

pub use wordperch_library_api::home::cinema::{Book, CatchUp, Home, Loan, Passage, Position, Shelf, Summary};

const READING_CHARS_PER_MINUTE: i64 = 1500;
const CHAPTER_MIN_CHARS: i64 = 1000;
const FOREIGN_PAGES: &str = "(e.text_version LIKE 'wp-pdf-text-%' AND e.text_version <> 'wp-pdf-text-1')";

fn minutes_for(chars: i64) -> i32 {
    to_int((chars + READING_CHARS_PER_MINUTE - 1) / READING_CHARS_PER_MINUTE)
}

fn to_int(value: i64) -> i32 {
    value.wrap()
}

fn section_words(db: &Connection, edition: &str) -> rusqlite::Result<Vec<(String, i64, i64)>> {
    db.prepare_cached(
        "SELECT href, LENGTH(text),
        CASE WHEN LENGTH(t) = 0 THEN 0 ELSE 1 + LENGTH(t) - LENGTH(REPLACE(REPLACE(REPLACE(t, ' ', ''), char(10), ''), char(9), '')) END
        FROM (SELECT href, text, TRIM(text, ' ' || char(9) || char(10) || char(13)) AS t, rowid AS r FROM reading_resource WHERE edition_id=?)
        ORDER BY r",
    )?
    .query_map([edition], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<i64>>(1)?.unwrap_or(0).max(0),
            r.get::<_, Option<i64>>(2)?.unwrap_or(0).max(0),
        ))
    })?
    .collect()
}

pub fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
    let sections = section_words(db, edition)?;
    let total: i64 = sections.iter().map(|s| s.1).sum();
    let words: i64 = sections.iter().map(|s| s.2).sum();
    let chapters = to_int(i64::try_from(sections.iter().filter(|s| s.1 >= CHAPTER_MIN_CHARS).count()).unwrap_or(0));
    let Some(href) = href.filter(|h| sections.iter().any(|s| s.0 == *h)) else {
        return Ok(Position {
            percent: 0,
            chapter: None,
            chapters,
            minutes_left: minutes_for(total),
            minutes: minutes_for(total),
            words_left: to_int(words),
            words: to_int(words),
        });
    };
    let (mut read, mut words_read, mut chapter) = (0_i64, 0_i64, 0);
    for (h, length, w) in &sections {
        if *length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if h == href {
            let into = i64::from(offset).clamp(0, *length);
            read += into;
            if *length > 0 {
                words_read += w * into / length;
            }
            break;
        }
        read += length;
        words_read += w;
    }
    let percent = if total <= 0 {
        let index = sections.iter().position(|s| s.0 == href).unwrap_or(0);
        to_int(i64::try_from(index * 100 / sections.len()).unwrap_or(0))
    } else {
        to_int(read * 100 / total).clamp(0, 100)
    };
    Ok(Position {
        percent,
        chapter: Some(chapter.max(1)),
        chapters,
        minutes_left: minutes_for(total - read),
        minutes: minutes_for(total),
        words_left: to_int(words - words_read).max(0),
        words: to_int(words),
    })
}

fn first_creator(fields: Option<&str>) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(fields?).ok()?;
    match value.get("creators")?.as_array()?.first()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Null => Some("null".into()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => None,
    }
}

type EditionRow = (String, Option<String>, Option<String>, Option<i32>, Option<i64>);

pub fn summaries(db: &Connection, principal: &str, books: &[String]) -> rusqlite::Result<HashMap<String, Summary>> {
    let mut out = HashMap::new();
    for book in books {
        let row: Option<EditionRow> = db
            .query_row_cached(
                &format!(
                    "
            SELECT e.id, m.fields, c.href, c.utf16_offset, c.saved_at
            FROM reading_edition e
            LEFT JOIN edition_metadata m ON m.edition_id = e.id
            LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
            WHERE (e.series_id = ?2 OR e.series_id IN (SELECT alias FROM work_alias WHERE work_id=?2))
            ORDER BY {FOREIGN_PAGES}, (c.revision IS NOT NULL) DESC,c.saved_at DESC,e.rowid DESC
            LIMIT 1
        "
                ),
                params![principal, book],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((edition, fields, href, offset, saved_at)) = row else {
            continue;
        };
        let offset = if href.is_some() { offset.unwrap_or(0) } else { 0 };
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
                saved_at: if href.is_some() { saved_at.unwrap_or(0) } else { 0 },
                href,
                position,
                recency,
                offset,
                edition,
            },
        );
    }
    Ok(out)
}

fn java_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09..=0x0d)
}

fn collapse(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut space = false;
    for &u in units {
        if java_space(u) {
            if !space {
                out.push(0x20);
            }
            space = true;
        } else {
            out.push(u);
            space = false;
        }
    }
    out
}

fn trim_units(units: &[u16]) -> &[u16] {
    let white = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(utf16::is_whitespace);
    let start = units.iter().position(|u| !white(u)).unwrap_or(units.len());
    let end = units.iter().rposition(|u| !white(u)).map_or(start, |e| e + 1);
    units.get(start..end.max(start)).unwrap_or_default()
}

fn before_last_space(units: &[u16]) -> &[u16] {
    units
        .iter()
        .rposition(|u| *u == 0x20)
        .and_then(|at| units.get(..at))
        .unwrap_or(units)
}

pub fn passage_at(db: &Connection, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<String>> {
    let text: Option<String> = db
        .query_row_cached(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let Some(text) = text.filter(|t| !utf16::is_blank(t)) else {
        return Ok(None);
    };
    Ok(passage(&text.encode_utf16().collect::<Vec<_>>(), offset))
}

fn passage(t: &[u16], offset: i32) -> Option<String> {
    const CLOSERS: [u16; 4] = [0x22, 0x201d, 0x2019, 0x29];
    let n = t.len();
    let white = |u: u16| char::from_u32(u32::from(u)).is_some_and(utf16::is_whitespace);
    let is_end = |i: usize| {
        t.get(i).is_some_and(|u| matches!(u, 0x2e | 0x21 | 0x3f | 0x0a))
            && t.get(i + 1).is_none_or(|&next| white(next) || CLOSERS.contains(&next))
    };
    let at = usize::try_from(offset.max(0)).unwrap_or(0).min(n);
    let mut start = at;
    while start > 0 && !is_end(start - 1) {
        start -= 1;
    }
    let mut end = at;
    while end < n && (end - start < 40 || !is_end(end)) {
        end += 1;
    }
    if end < n {
        end += 1;
    }
    while t.get(end).is_some_and(|u| CLOSERS.contains(u)) {
        end += 1;
    }
    let collapsed = collapse(t.get(start..end).unwrap_or_default());
    let mut passage = trim_units(&collapsed).to_vec();
    if passage.len() > 240 {
        let mut cut = before_last_space(passage.get(..240).unwrap_or_default()).to_vec();
        cut.push(0x2026);
        passage = cut;
    }
    (passage.len() >= 12).then(|| utf16::from_units(&passage))
}

pub fn clip(text: &str, max: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let collapsed = collapse(&units);
    let t = trim_units(&collapsed);
    if t.len() <= max {
        return utf16::from_units(t);
    }
    let head = t.get(..max - 1).unwrap_or_default();
    let mut cut = before_last_space(head);
    while let Some((last, rest)) = cut.split_last() {
        if matches!(*last, 0x2c | 0x3b | 0x3a | 0x20) {
            cut = rest;
        } else {
            break;
        }
    }
    let mut out = cut.to_vec();
    out.push(0x2026);
    utf16::from_units(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_and_finds_passages() {
        assert_eq!(clip("  a   b\tc ", 160), "a b c");
        assert_eq!(clip("one two, three four", 12), "one two…");
        assert_eq!(clip("abcdefghij", 5), "abcd…");
        let text: Vec<u16> = "First line here. The second sentence is where we stopped reading today. Third."
            .encode_utf16()
            .collect();
        assert_eq!(
            passage(&text, 30).as_deref(),
            Some("The second sentence is where we stopped reading today.")
        );
        assert_eq!(passage(&"Short.".encode_utf16().collect::<Vec<_>>(), 0), None);
    }
}
