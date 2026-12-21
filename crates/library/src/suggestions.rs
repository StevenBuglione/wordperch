mod accept;
mod found;
mod service;

use std::collections::HashSet;

use rusqlite::{Connection, params};
use wordperch_core::{java, utf16};
use wordperch_store::{Error, Result};

use crate::notes::{self, Note};
pub use accept::accept;
use found::{files, merges, tagging};
pub use wordperch_library_api::suggestions::{Accept, Accepted, Suggestion};

const MAX: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Merge,
    File,
    Tag,
}

#[derive(Debug, Clone)]
struct Candidate {
    id: String,
    kind: Kind,
    note: Note,
    edition: String,
    other: Option<Note>,
    value: Option<String>,
    reason: String,
}

fn id_of(principal: &str, parts: &[&str]) -> String {
    let mut joined = principal.to_owned();
    for part in parts {
        joined.push('|');
        joined.push_str(part);
    }
    java::name_uuid(joined.as_bytes())
}

fn studied(body: &str) -> bool {
    ["explanation", "recap", "flashcard", "reflection"]
        .iter()
        .any(|tag| body.ends_with(&format!("\n\n#{tag}")))
}

fn tag_unit(u: u16) -> bool {
    utf16::unit_is_letter_or_digit(u) || u == u16::from(b'_') || u == u16::from(b'-')
}

fn without_trailing_joiners(mut tag: &[u16]) -> &[u16] {
    while let Some((&last, rest)) = tag.split_last()
        && (last == u16::from(b'-') || last == u16::from(b'_'))
    {
        tag = rest;
    }
    tag
}

pub fn tags(body: &str) -> Vec<String> {
    let units: Vec<u16> = body.encode_utf16().collect();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(&unit) = units.get(i) {
        let after_word = i
            .checked_sub(1)
            .and_then(|before| units.get(before))
            .is_some_and(|&b| tag_unit(b) || b == u16::from(b'&'));
        if unit != u16::from(b'#') || after_word {
            i += 1;
            continue;
        }
        let rest = units.get(i + 1..).unwrap_or_default();
        let length = rest.iter().take_while(|&&u| tag_unit(u)).count();
        let tag = without_trailing_joiners(rest.get(..length).unwrap_or_default());
        if tag.iter().any(|&u| utf16::unit_is_letter(u)) {
            let tag = utf16::from_units(tag).to_lowercase();
            if !found.contains(&tag) {
                found.push(tag);
            }
        }
        i += 1 + length;
    }
    found
}

fn letter_or_number(c: char) -> bool {
    utf16::is_letter(c) || utf16::is_number(c)
}

fn without_tags(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        let tag_char = |c: &char| letter_or_number(*c) || *c == '_' || *c == '-';
        if c == '#' && chars.peek().is_some_and(tag_char) {
            while chars.next_if(tag_char).is_some() {}
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn has_word(text: &str, words: &[char]) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let fold = |c: char| c.to_ascii_lowercase();
    (0..chars.len()).any(|at| {
        chars
            .get(at..at + words.len())
            .is_some_and(|window| window.iter().zip(words).all(|(a, b)| fold(*a) == fold(*b)))
            && at
                .checked_sub(1)
                .and_then(|before| chars.get(before))
                .is_none_or(|c| !letter_or_number(*c))
            && chars.get(at + words.len()).is_none_or(|c| !letter_or_number(*c))
    })
}

fn mentions(note: &Note, tag: &str) -> bool {
    let words: Vec<char> = tag
        .chars()
        .map(|c| if c == '-' || c == '_' { ' ' } else { c })
        .collect();
    has_word(&without_tags(&note.body), &words) || has_word(&note.quote, &words)
}

fn placed(db: &Connection, principal: &str) -> rusqlite::Result<Vec<(Note, String)>> {
    db.prepare_cached(&format!(
        "SELECT {} FROM reader_note WHERE principal_id=? AND placement IS NULL ORDER BY book_id, href, start_offset LIMIT 5000",
        notes::COLUMNS
    ))?
    .query_map([principal], notes::read)?
    .collect()
}

pub fn noted_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
    let mut books: Vec<String> = Vec::new();
    for (note, _) in placed(db, principal)? {
        if !books.contains(&note.book_id) {
            books.push(note.book_id);
        }
    }
    Ok(books)
}

fn candidates<S: std::hash::BuildHasher>(
    db: &Connection,
    principal: &str,
    books: Option<&HashSet<String, S>>,
) -> rusqlite::Result<Vec<Candidate>> {
    let all: Vec<(Note, String)> = placed(db, principal)?
        .into_iter()
        .filter(|(n, _)| books.is_none_or(|b| b.contains(&n.book_id)) && !studied(&n.body))
        .collect();
    let mut out = Vec::new();
    let mut used: HashSet<String> = HashSet::new();
    merges(db, principal, &all, &mut used, &mut out)?;
    files(db, principal, &all, &mut used, &mut out)?;
    tagging(principal, &all, &used, &mut out);
    out.truncate(MAX);
    Ok(out)
}

fn merged(db: &Connection, a: &Note, b: &Note, edition: &str) -> rusqlite::Result<Note> {
    let (start, end) = (a.start.min(b.start), a.end.max(b.end));
    let passage = notes::section(db, edition, &a.href)?.and_then(|text| {
        let units = utf16::utf16_len(&text);
        let (from, to) = (usize::try_from(start).ok()?, usize::try_from(end).ok()?);
        (to <= units)
            .then(|| utf16::substring(&text, from, to))
            .flatten()
            .map(|p| utf16::take(utf16::trim(&p), 4000).into_owned())
    });
    let quote = passage.unwrap_or_else(|| format!("{} {}", a.quote, b.quote));
    let body = [&a.body, &b.body]
        .into_iter()
        .filter(|b| !utf16::is_blank(b))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(Note {
        start,
        end,
        quote,
        body,
        ..a.clone()
    })
}

fn tagged(note: &Note, tag: &str) -> Note {
    let space = if utf16::is_blank(&note.body) { "" } else { " " };
    let body = format!("{}{space}#{tag}", note.body.trim_end_matches(utf16::is_whitespace));
    Note {
        body: utf16::trim(&body).to_owned(),
        ..note.clone()
    }
}

impl Kind {
    const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::File => "file",
            Self::Tag => "tag",
        }
    }
}

fn after(db: &Connection, c: &Candidate) -> rusqlite::Result<Note> {
    Ok(match (c.kind, &c.other, &c.value) {
        (Kind::Merge, Some(other), _) => merged(db, &c.note, other, &c.edition)?,
        (Kind::File, _, Some(chapter)) => Note {
            chapter: chapter.parse().ok(),
            ..c.note.clone()
        },
        (_, _, value) => tagged(&c.note, value.as_deref().unwrap_or_default()),
    })
}

pub fn list<S: std::hash::BuildHasher>(
    db: &Connection,
    principal: &str,
    books: Option<&HashSet<String, S>>,
    now: i64,
) -> Result<Vec<Suggestion>> {
    let found = candidates(db, principal, books)?;
    let decided: HashSet<String> = db
        .prepare_cached("SELECT id FROM note_suggestion WHERE principal_id=? AND status<>'open'")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let ids: HashSet<&str> = found.iter().map(|c| c.id.as_str()).collect();
    let open: Vec<String> = db
        .prepare_cached("SELECT id FROM note_suggestion WHERE principal_id=? AND status='open'")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if books.is_none() {
        for old in open.iter().filter(|old| !ids.contains(old.as_str())) {
            db.execute(
                "UPDATE note_suggestion SET status='stale', decided_at=? WHERE id=?",
                params![now, old],
            )?;
        }
    }
    let shown: Vec<&Candidate> = found.iter().filter(|c| !decided.contains(&c.id)).collect();
    for c in &shown {
        db.execute(
            "INSERT OR IGNORE INTO note_suggestion(id, principal_id, kind, note_id, other_id, value, status, created_at) VALUES(?,?,?,?,?,?,'open',?)",
            params![c.id, principal, c.kind.name(), c.note.id, c.other.as_ref().map(|o| &o.id), c.value, now],
        )?;
    }
    shown
        .into_iter()
        .map(|c| {
            Ok(Suggestion {
                id: c.id.clone(),
                kind: c.kind.name(),
                book_id: c.note.book_id.clone(),
                note: c.note.clone(),
                other: c.other.clone(),
                value: c.value.clone(),
                after: after(db, c)?,
                reason: c.reason.clone(),
            })
        })
        .collect()
}

pub fn skip(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    let changed = db.execute(
        "UPDATE note_suggestion SET status='skipped', decided_at=? WHERE id=? AND principal_id=? AND status IN ('open','skipped')",
        params![now, id, principal],
    )?;
    if changed == 0 {
        return Err(Error::Failure("suggestion_not_found"));
    }
    Ok(())
}

fn is_operation(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

pub fn forget_book_results(db: &Connection, principal: &str, book: &str) -> Result<()> {
    let affected: Vec<(String, String)> = db
        .prepare_cached(
            "SELECT operation_id, result FROM note_operation WHERE principal_id=? AND EXISTS (
                SELECT 1 FROM json_each(note_operation.result,'$.changed') WHERE json_extract(value,'$.bookId')=?)",
        )?
        .query_map([principal, book], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut kept = Vec::with_capacity(affected.len());
    for (operation, result) in affected {
        let mut result: Accepted =
            serde_json::from_str(&result).map_err(|_| Error::Internal("a stored accept didn't read"))?;
        result.changed.retain(|note| note.book_id != book);
        kept.push((operation, result.stored()));
    }
    let mut update = db.prepare_cached("UPDATE note_operation SET result=? WHERE principal_id=? AND operation_id=?")?;
    for (operation, result) in kept {
        update.execute(params![result, principal, operation])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_read_as_the_apps_write_them() {
        assert_eq!(tags("#Ideas and #ideas, a#b &#x #-- #9 #été_"), ["ideas", "été"]);
        assert_eq!(tags("#x1-"), ["x1"]);
        assert_eq!(without_tags("see #idea-one here #"), "see   here #");
    }

    #[test]
    fn mentions_are_whole_words_folded_as_ascii() {
        let words: Vec<char> = "sea".chars().collect();
        assert!(has_word("The SEA rose", &words));
        assert!(!has_word("seasons", &words));
        assert!(!has_word("ésea", &words));
        let words: Vec<char> = "é".chars().collect();
        assert!(!has_word("É", &words));
    }

    #[test]
    fn ids_are_name_based() {
        assert_eq!(id_of("r", &["tag", "n", "1", "x"]), java::name_uuid(b"r|tag|n|1|x"));
        assert!(is_operation("0f8fad5b-d9cb-469f-a165-70867728950e"));
        assert!(!is_operation("0F8FAD5B-d9cb-469f-a165-70867728950e"));
    }
}
