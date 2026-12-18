//! What WordPerch suggests for a reader's notebook, and the reader's answers (Kotlin `NoteSuggestionStore`): merge
//! two notes on the same or neighbouring passages, file a note under the chapter its passage is in, or add a tag the
//! reader already uses to a note that mentions it.
//!
//! Listing them (for the books the reader can see), skipping one and accepting a batch are here. Accepting works the suggestions out again over all the reader's notes, so it must find exactly what
//! Kotlin finds: a suggestion's ID is a name-based UUID of its evidence, and text is read as Kotlin reads it (UTF-16
//! characters, Java's letters, ASCII-only case folding).

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::{java, kotlin};

use crate::notes::{self, Absorbed, Note};

/// The most suggestions shown at once.
const MAX: usize = 40;

/// `AcceptSuggestions`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accept {
    pub operation: String,
    pub ids: Vec<String>,
}

/// `SuggestionsAccepted`, in Kotlin's field order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Accepted {
    pub accepted: Vec<String>,
    pub changed: Vec<Note>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub stale: Vec<String>,
}

impl Accepted {
    /// As Kotlin keeps it for a replay (`encodeDefaults = false`): no empty `removed` or `stale`.
    fn stored(&self) -> String {
        let mut out = serde_json::Map::new();
        out.insert("accepted".into(), serde_json::json!(self.accepted));
        out.insert(
            "changed".into(),
            serde_json::Value::Array(self.changed.iter().map(Note::stored).collect()),
        );
        if !self.removed.is_empty() {
            out.insert("removed".into(), serde_json::json!(self.removed));
        }
        if !self.stale.is_empty() {
            out.insert("stale".into(), serde_json::json!(self.stale));
        }
        serde_json::Value::Object(out).to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// `UUID.nameUUIDFromBytes` of the reader and the evidence, joined with `|`.
fn id_of(principal: &str, parts: &[&str]) -> String {
    let mut joined = principal.to_owned();
    for part in parts {
        joined.push('|');
        joined.push_str(part);
    }
    java::name_uuid(joined.as_bytes())
}

/// Whether a body ends in a study entry's marker paragraph (Kotlin `StudyMarker.of`).
fn studied(body: &str) -> bool {
    ["explanation", "recap", "flashcard", "reflection"]
        .iter()
        .any(|tag| body.ends_with(&format!("\n\n#{tag}")))
}

/// Tags in a note's words, as the apps find them: `#` then letters, digits, `_` or `-`, not after a word or `&`;
/// trailing `-` and `_` dropped, and at least one letter. Lower-cased, in the order written, each once.
pub fn tags(body: &str) -> Vec<String> {
    let units: Vec<u16> = body.encode_utf16().collect();
    let word = |u: u16| kotlin::unit_is_letter_or_digit(u) || u == u16::from(b'_') || u == u16::from(b'-');
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while i < units.len() {
        let after_word = i > 0 && (word(units[i - 1]) || units[i - 1] == u16::from(b'&'));
        if units[i] == u16::from(b'#') && !after_word {
            let mut j = i + 1;
            while j < units.len() && word(units[j]) {
                j += 1;
            }
            let mut end = j;
            while end > i + 1 && (units[end - 1] == u16::from(b'-') || units[end - 1] == u16::from(b'_')) {
                end -= 1;
            }
            let tag = &units[i + 1..end];
            if tag.iter().any(|&u| kotlin::unit_is_letter(u)) {
                let tag = kotlin::from_units(tag).to_lowercase();
                if !found.contains(&tag) {
                    found.push(tag);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    found
}

fn letter_or_number(c: char) -> bool {
    kotlin::is_letter(c) || kotlin::is_number(c)
}

/// `body` with each `#` tag (`#[\p{L}\p{N}_-]+`) replaced by a space.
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

/// Whether `text` has `words` as a whole word: Java's `(?i)(?<![\p{L}\p{N}])words(?![\p{L}\p{N}])`, whose case
/// folding is ASCII only.
fn has_word(text: &str, words: &[char]) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let fold = |c: char| c.to_ascii_lowercase();
    (0..chars.len()).any(|at| {
        at + words.len() <= chars.len()
            && (at == 0 || !letter_or_number(chars[at - 1]))
            && chars[at..at + words.len()]
                .iter()
                .zip(words)
                .all(|(a, b)| fold(*a) == fold(*b))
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

/// The reader's notes that sit on their book's text, with their editions (Kotlin `ReaderNoteStore.placed`).
fn placed(db: &Connection, principal: &str) -> rusqlite::Result<Vec<(Note, String)>> {
    db.prepare(&format!(
        "SELECT {} FROM reader_note WHERE principal_id=? AND placement IS NULL ORDER BY book_id, href, start_offset LIMIT 5000",
        notes::COLUMNS
    ))?
    .query_map([principal], notes::read)?
    .collect()
}

/// The books the reader's placed notes are in, each once, in the notes' order.
pub fn noted_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
    let mut books: Vec<String> = Vec::new();
    for (note, _) in placed(db, principal)? {
        if !books.contains(&note.book_id) {
            books.push(note.book_id);
        }
    }
    Ok(books)
}

/// Every suggestion the reader's notes give now, in `books` when given (Kotlin `candidates`).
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

/// Notes on one section of one edition of a book: book, edition, href.
type Passage<'a> = (&'a str, &'a str, &'a str);

/// Merge: notes on the same passage, or on passages that touch with nothing but spaces or punctuation between.
fn merges(
    db: &Connection,
    principal: &str,
    all: &[(Note, String)],
    used: &mut HashSet<String>,
    out: &mut Vec<Candidate>,
) -> rusqlite::Result<()> {
    let mut groups: Vec<(Passage<'_>, Vec<&(Note, String)>)> = Vec::new();
    for pair in all {
        let key = (pair.0.book_id.as_str(), pair.1.as_str(), pair.0.href.as_str());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.push(pair),
            None => groups.push((key, vec![pair])),
        }
    }
    for ((_, edition, href), mut group) in groups {
        group.sort_by_key(|(n, _)| n.start);
        let mut section: Option<Vec<u16>> = None;
        for k in 0..group.len().saturating_sub(1) {
            let (a, a_edition) = group[k];
            let b = &group[k + 1].0;
            if used.contains(&a.id) || used.contains(&b.id) || a.end.max(b.end) - a.start > 4000 {
                continue;
            }
            if b.start > a.end {
                if section.is_none() {
                    section = Some(
                        notes::section(db, edition, href)?
                            .unwrap_or_default()
                            .encode_utf16()
                            .collect(),
                    );
                }
                let text = section.as_deref().unwrap_or_default();
                let between = usize::try_from(a.end).ok().zip(usize::try_from(b.start).ok());
                let touching = between.is_some_and(|(from, to)| {
                    to <= text.len() && !text[from..to].iter().any(|&u| kotlin::unit_is_letter_or_digit(u))
                });
                if !touching {
                    continue;
                }
            }
            if !kotlin::is_blank(&a.body)
                && !kotlin::is_blank(&b.body)
                && kotlin::utf16_len(&a.body) + kotlin::utf16_len(&b.body) > 7800
            {
                continue;
            }
            let revisions = (a.revision.to_string(), b.revision.to_string());
            let place = a.chapter.map_or_else(String::new, |c| format!(" in Chapter {c}"));
            let reason = if b.start < a.end {
                format!("Both notes are on the same passage{place}.")
            } else {
                format!("These notes are on passages that follow each other{place}.")
            };
            out.push(Candidate {
                id: id_of(principal, &["merge", &a.id, &revisions.0, &b.id, &revisions.1]),
                kind: Kind::Merge,
                note: a.clone(),
                edition: a_edition.clone(),
                other: Some(b.clone()),
                value: None,
                reason,
            });
            used.insert(a.id.clone());
            used.insert(b.id.clone());
        }
    }
    Ok(())
}

/// File: a note whose chapter isn't the one its passage is in.
fn files(
    db: &Connection,
    principal: &str,
    all: &[(Note, String)],
    used: &mut HashSet<String>,
    out: &mut Vec<Candidate>,
) -> rusqlite::Result<()> {
    let mut chapters: HashMap<(String, String), Option<i32>> = HashMap::new();
    for (n, edition) in all {
        if used.contains(&n.id) {
            continue;
        }
        let key = (edition.clone(), n.href.clone());
        let chapter = if let Some(chapter) = chapters.get(&key) {
            *chapter
        } else {
            let chapter = notes::chapter(db, edition, &n.href)?;
            chapters.insert(key, chapter);
            chapter
        };
        let Some(chapter) = chapter else { continue };
        if Some(chapter) == n.chapter {
            continue;
        }
        let value = chapter.to_string();
        let reason = match n.chapter {
            None => format!("This note isn't filed under a chapter yet; its passage is in Chapter {chapter}."),
            Some(filed) => format!("Its passage is in Chapter {chapter}, not Chapter {filed}."),
        };
        out.push(Candidate {
            id: id_of(principal, &["file", &n.id, &n.revision.to_string(), &value]),
            kind: Kind::File,
            note: n.clone(),
            edition: edition.clone(),
            other: None,
            value: Some(value),
            reason,
        });
        used.insert(n.id.clone());
    }
    Ok(())
}

/// Tag: a tag on two or more notes, for a note that mentions it without it.
fn tagging(principal: &str, all: &[(Note, String)], used: &HashSet<String>, out: &mut Vec<Candidate>) {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (n, _) in all {
        for tag in tags(&n.body) {
            match counts.iter_mut().find(|(t, _)| *t == tag) {
                Some((_, count)) => *count += 1,
                None => counts.push((tag, 1)),
            }
        }
    }
    counts.retain(|(_, count)| *count >= 2);
    if counts.is_empty() {
        return;
    }
    for (n, edition) in all {
        if used.contains(&n.id) {
            continue;
        }
        let has = tags(&n.body);
        // The most used; the first of those as Kotlin's `maxByOrNull` keeps it.
        let mut best: Option<&(String, usize)> = None;
        for entry in counts.iter().filter(|(t, _)| !has.contains(t) && mentions(n, t)) {
            if best.is_none_or(|b| entry.1 > b.1) {
                best = Some(entry);
            }
        }
        let Some((tag, count)) = best else { continue };
        let reason = format!(
            "It mentions \u{201c}{}\u{201d}, and {count} of your notes are tagged #{tag}.",
            tag.replace('-', " ")
        );
        out.push(Candidate {
            id: id_of(principal, &["tag", &n.id, &n.revision.to_string(), tag]),
            kind: Kind::Tag,
            note: n.clone(),
            edition: edition.clone(),
            other: None,
            value: Some(tag.clone()),
            reason,
        });
    }
}

/// The note as accepting a merge of `a` and `b` would leave it.
fn merged(db: &Connection, a: &Note, b: &Note, edition: &str) -> rusqlite::Result<Note> {
    let (start, end) = (a.start.min(b.start), a.end.max(b.end));
    let passage = notes::section(db, edition, &a.href)?.and_then(|text| {
        let units = kotlin::utf16_len(&text);
        let (from, to) = (usize::try_from(start).ok()?, usize::try_from(end).ok()?);
        (to <= units)
            .then(|| kotlin::substring(&text, from, to))
            .flatten()
            .map(|p| kotlin::take(kotlin::trim(&p), 4000).into_owned())
    });
    let quote = passage.unwrap_or_else(|| format!("{} {}", a.quote, b.quote));
    let body = [&a.body, &b.body]
        .into_iter()
        .filter(|b| !kotlin::is_blank(b))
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

/// The note with `tag` added at the end of its words.
fn tagged(note: &Note, tag: &str) -> Note {
    let space = if kotlin::is_blank(&note.body) { "" } else { " " };
    let body = format!("{}{space}#{tag}", note.body.trim_end_matches(kotlin::is_whitespace));
    Note {
        body: kotlin::trim(&body).to_owned(),
        ..note.clone()
    }
}

/// A suggestion as the notebook shows it (`NoteSuggestion`, every field written).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub kind: &'static str,
    pub book_id: String,
    pub note: Note,
    pub other: Option<Note>,
    pub value: Option<String>,
    pub after: Note,
    pub reason: String,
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

/// The note as accepting `c` would leave it (Kotlin `after`).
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

/// The open suggestions for the reader's notebook, in `books` when given (`NoteSuggestionStore.suggestions`): a
/// full pass also retires open ones whose evidence changed, and each one shown is recorded as open.
pub fn list<S: std::hash::BuildHasher>(
    db: &Connection,
    principal: &str,
    books: Option<&HashSet<String, S>>,
    now: i64,
) -> Result<Vec<Suggestion>> {
    let found = candidates(db, principal, books)?;
    let decided: HashSet<String> = db
        .prepare("SELECT id FROM note_suggestion WHERE principal_id=? AND status<>'open'")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let ids: HashSet<&str> = found.iter().map(|c| c.id.as_str()).collect();
    let open: Vec<String> = db
        .prepare("SELECT id FROM note_suggestion WHERE principal_id=? AND status='open'")?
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

/// Skips a suggestion; it stays away until one of its notes changes.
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

/// Forgets a book's notes in the reader's kept accept results (`forgetBookResults`), so replaying a mixed batch stays
/// idempotent without showing a forgotten note. A result that doesn't read fails, as Kotlin's decoding does.
pub fn forget_book_results(db: &Connection, principal: &str, book: &str) -> Result<()> {
    let affected: Vec<(String, String)> = db
        .prepare(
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
    let mut update = db.prepare("UPDATE note_operation SET result=? WHERE principal_id=? AND operation_id=?")?;
    for (operation, result) in kept {
        update.execute(params![result, principal, operation])?;
    }
    Ok(())
}

/// Accepts `ids` together: each note they change gets one new revision, however many of them touch it, and a
/// suggestion whose notes changed since is left out as stale. Sending the same `operation` again returns the first
/// result and changes nothing.
pub fn accept(db: &Connection, principal: &str, request: &Accept, now: i64) -> Result<Accepted> {
    if !is_operation(&request.operation) {
        return Err(Error::Failure("invalid_note"));
    }
    let stored: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
        "SELECT result FROM note_operation WHERE principal_id=? AND operation_id=?",
        [principal, &request.operation],
        |r| r.get(0),
    ))?;
    if let Some(stored) = stored {
        return serde_json::from_str(&stored).map_err(|_| Error::Internal("a stored accept didn't read"));
    }
    let mut wanted: Vec<&str> = Vec::new();
    for id in &request.ids {
        if !wanted.contains(&id.as_str()) {
            wanted.push(id);
        }
    }
    if wanted.len() > 200 {
        return Err(Error::Failure("invalid_note"));
    }
    let known: HashMap<String, String> = db
        .prepare("SELECT id, status FROM note_suggestion WHERE principal_id=?")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if wanted.iter().any(|id| !known.contains_key(*id)) {
        return Err(Error::Failure("suggestion_not_found"));
    }
    let already = |id: &str| known.get(id).is_some_and(|s| s == "accepted");
    let current = candidates::<std::hash::RandomState>(db, principal, None)?;
    let find = |id: &str| current.iter().rev().find(|c| c.id == id);
    let mut take: Vec<&Candidate> = wanted
        .iter()
        .filter(|id| !already(id))
        .filter_map(|id| find(id))
        .collect();
    let stale: Vec<String> = wanted
        .iter()
        .filter(|id| !already(id) && find(id).is_none())
        .map(|id| (*id).to_owned())
        .collect();
    // Merges first, then filing, then tags, each on the note as the earlier ones left it.
    take.sort_by_key(|c| c.kind as u8);
    let applied = apply(db, &take)?;
    let (changed, removed) = write(db, principal, &applied, now)?;
    for id in &applied.accepted {
        db.execute(
            "UPDATE note_suggestion SET status='accepted', decided_at=? WHERE id=?",
            params![now, id],
        )?;
    }
    for id in &stale {
        db.execute(
            "UPDATE note_suggestion SET status='stale', decided_at=? WHERE id=? AND status='open'",
            params![now, id],
        )?;
    }
    let mut accepted = applied.accepted;
    accepted.extend(wanted.iter().filter(|id| already(id)).map(|id| (*id).to_owned()));
    let result = Accepted {
        accepted,
        changed,
        removed,
        stale,
    };
    db.execute(
        "INSERT INTO note_operation(principal_id, operation_id, result, created_at) VALUES(?,?,?,?)",
        params![principal, request.operation, result.stored(), now],
    )?;
    Ok(result)
}

/// Writes what a batch did: one revision for each note it changed, and the notes merged into others gone, in the
/// order Kotlin's `HashSet` gives them.
fn write(db: &Connection, principal: &str, applied: &Applied, now: i64) -> Result<(Vec<Note>, Vec<String>)> {
    let mut changed = Vec::new();
    for (id, (after, edition)) in &applied.state {
        if applied.removed.contains(id) {
            continue;
        }
        let before = &applied.originals[id];
        let reasons = applied.reasons[id].join("+");
        let keep = applied
            .absorbed
            .iter()
            .find(|(into, _)| into == id)
            .map(|(_, (n, e))| Absorbed::stored(n, e));
        changed.push(notes::commit(
            db,
            principal,
            before,
            edition,
            after,
            &reasons,
            now,
            keep.as_deref(),
        )?);
    }
    let removed = java::hash_set_order(applied.removed.iter().cloned());
    for gone in &removed {
        let into = applied
            .absorbed
            .iter()
            .find(|(_, (n, _))| n.id == *gone)
            .map_or_else(String::new, |(into, _)| into.clone());
        db.execute(
            "DELETE FROM reader_note WHERE id=? AND principal_id=?",
            [gone, principal],
        )?;
        db.execute(
            "INSERT OR REPLACE INTO reader_note_absorbed(id, principal_id, into_id) VALUES(?,?,?)",
            [gone, principal, &into],
        )?;
    }
    Ok((changed, removed))
}

/// What a batch of suggestions does to the notes, before anything is written.
#[derive(Default)]
struct Applied {
    /// Each changed note as it ends, with its edition, in the order first changed.
    state: Vec<(String, (Note, String))>,
    originals: HashMap<String, Note>,
    reasons: HashMap<String, Vec<&'static str>>,
    /// A merged note's ID, with the note it took in and that note's edition.
    absorbed: Vec<(String, (Note, String))>,
    removed: Vec<String>,
    accepted: Vec<String>,
}

fn apply(db: &Connection, take: &[&Candidate]) -> rusqlite::Result<Applied> {
    let mut out = Applied::default();
    for c in take {
        let other = c.other.as_ref();
        if out.removed.contains(&c.note.id) || other.is_some_and(|o| out.removed.contains(&o.id)) {
            continue;
        }
        let at = out.state.iter().position(|(id, _)| *id == c.note.id);
        let base = at.map_or_else(|| c.note.clone(), |i| out.state[i].1.0.clone());
        out.originals.entry(c.note.id.clone()).or_insert_with(|| c.note.clone());
        let value = c.value.as_deref().unwrap_or_default();
        let (next, reason) = match (c.kind, other) {
            (Kind::Merge, Some(other)) => {
                let next = merged(db, &base, other, &c.edition)?;
                match out.absorbed.iter_mut().find(|(id, _)| *id == c.note.id) {
                    Some(entry) => entry.1 = (other.clone(), c.edition.clone()),
                    None => out
                        .absorbed
                        .push((c.note.id.clone(), (other.clone(), c.edition.clone()))),
                }
                if !out.removed.contains(&other.id) {
                    out.removed.push(other.id.clone());
                }
                (next, "merge")
            }
            (Kind::File, _) => (
                Note {
                    chapter: value.parse().ok(),
                    ..base
                },
                "file",
            ),
            _ if tags(&base.body).iter().any(|t| t == value) => (base, "tag"),
            _ => (tagged(&base, value), "tag"),
        };
        match at {
            Some(i) => out.state[i].1 = (next, c.edition.clone()),
            None => out.state.push((c.note.id.clone(), (next, c.edition.clone()))),
        }
        let reasons = out.reasons.entry(c.note.id.clone()).or_default();
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
        out.accepted.push(c.id.clone());
    }
    Ok(out)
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
