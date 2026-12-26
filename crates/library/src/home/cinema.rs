mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::sentences;
use wordperch_core::utf16;

use crate::catalog::states;
pub use wordperch_library_api::home::cinema::{Book, CatchUp, Home, Loan, Passage, Position, Shelf, Summary};

const FOREIGN_PAGES: &str = "(e.text_version LIKE 'wp-pdf-text-%' AND e.text_version <> 'wp-pdf-text-1')";

pub fn position(db: &Connection, edition: &str, href: Option<&str>, offset: i32) -> rusqlite::Result<Position> {
    let at = states::position(db, edition, href, offset)?;
    Ok(Position {
        percent: at.percent,
        chapter: at.chapter,
        chapters: at.chapters,
        minutes_left: at.minutes_left,
        minutes: at.minutes,
        words_left: at.words_left,
        words: at.words,
        chapter_words_left: at.chapter_words_left,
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
    let n = t.len();
    let white = |u: u16| char::from_u32(u32::from(u)).is_some_and(utf16::is_whitespace);
    let is_end = |i: usize| {
        sentences::is_end(t, i)
            || t.get(i) == Some(&0x0a) && t.get(i + 1).is_none_or(|&next| white(next) || sentences::closes(next))
    };
    let at = usize::try_from(offset.max(0)).unwrap_or(0).min(n);
    let mut start = at;
    while start > 0 && !is_end(start - 1) {
        start -= 1;
    }
    while start > 0 && start < at && t.get(start).is_some_and(|u| sentences::closes(*u)) {
        start += 1;
    }
    let mut end = at;
    while end < n && (end - start < 40 || !is_end(end)) {
        end += 1;
    }
    if end < n {
        end += 1;
    }
    while t.get(end).is_some_and(|u| sentences::closes(*u)) {
        end += 1;
    }
    let collapsed = collapse(t.get(start..end).unwrap_or_default());
    let mut passage = trim_units(&collapsed).to_vec();
    if passage.len() > 240 {
        let mut cut = before_last_space(passage.get(..240).unwrap_or_default());
        while cut.strip_suffix(&[0x2e]).is_some_and(sentences::ends_shortened) {
            cut = before_last_space(cut);
        }
        let mut cut = cut.to_vec();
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

    fn last_words(text: &str, near: &str) -> Option<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let before = text.split(near).next().unwrap().encode_utf16().count();
        passage(&units, i32::try_from(before).unwrap())
    }

    #[test]
    fn a_title_or_an_initial_does_not_end_the_last_words() {
        let text = "The lamps were lit early. She had long expected to meet the famous Mr. Pell and \
                    his cousin J. Marsh there. Nobody came.";
        let whole = "She had long expected to meet the famous Mr. Pell and his cousin J. Marsh there.";
        for near in ["She had", "famous", "Pell", "Marsh"] {
            assert_eq!(last_words(text, near).as_deref(), Some(whole), "from {near}");
        }
    }

    #[test]
    fn a_closing_mark_stays_with_the_words_before_it() {
        let text = "“I must go.” She waited beside the old harbour wall all day.";
        assert_eq!(
            last_words(text, "waited").as_deref(),
            Some("She waited beside the old harbour wall all day.")
        );
    }

    #[test]
    fn last_words_cut_for_length_do_not_stop_at_a_title() {
        let text = format!("{}Mr. Pell{}.", "tide ".repeat(47), " waited".repeat(20));
        let told = last_words(&text, "Pell").unwrap();
        assert!(told.ends_with("tide…"), "{told}");
    }
}
