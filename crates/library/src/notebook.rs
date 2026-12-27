mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde_json::value::RawValue;
use wordperch_core::utf16;
use wordperch_store::{Error, Result};

use crate::notes::{self, Note};
use wordperch_library_api::notebook::{
    Card, IMPORTED, NoteText, Noted, Span, UNKNOWN_BOOK, UNTITLED, UNTITLED_IMPORT, Within,
};
pub use wordperch_library_api::notebook::{Entry, Grade, Page, Review};

fn review_read(r: &Row<'_>, now: i64) -> rusqlite::Result<Review> {
    let due_at: i64 = r.get("due_at")?;
    Ok(Review {
        id: r.get("id")?,
        revision: r.get("revision")?,
        streak: r.get("streak")?,
        due_at,
        due: due_at <= now,
    })
}

const fn review_days_if_recalled(this: &Review) -> i64 {
    match this.streak {
        0 => 1,
        1 => 3,
        2 => 7,
        3 => 14,
        _ => 30,
    }
}

fn review_after(this: &Review, recalled: bool, now: i64) -> Review {
    Review {
        id: this.id.clone(),
        revision: this.revision + 1,
        streak: if recalled { (this.streak + 1).min(5) } else { 0 },
        due_at: now
            + if recalled {
                review_days_if_recalled(this) * 86_400
            } else {
                600
            },
        due: false,
    }
}

fn hex_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn operation_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

pub fn grade(db: &Connection, principal: &str, input: &Grade, now: i64) -> Result<Review> {
    if !operation_id(&input.operation_id) || !hex_id(&input.review_id) || !(0..i32::MAX).contains(&input.revision) {
        return Err(Error::Failure("invalid_card_grade"));
    }
    let current = db
        .query_row_cached(
            "SELECT * FROM ai_card_review WHERE principal_id=? AND id=?",
            [principal, &input.review_id],
            |r| review_read(r, now),
        )
        .optional()?
        .ok_or(Error::Failure("note_not_found"))?;
    let seen = db
        .query_row_cached(
            "SELECT review_id, base_revision, recalled FROM ai_card_action WHERE principal_id=? AND operation_id=?",
            [principal, &input.operation_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?, r.get::<_, bool>(2)?)),
        )
        .optional()?;
    if let Some((review, revision, recalled)) = seen {
        if review != input.review_id || revision != input.revision || recalled != input.recalled {
            return Err(Error::Failure("operation_reused"));
        }
        return Ok(current);
    }
    if input.revision != current.revision || !current.due {
        return Err(Error::Failure("card_review_changed"));
    }
    let next = review_after(&current, input.recalled, now);
    let changed = db.execute(
        "UPDATE ai_card_review SET revision=?, streak=?, due_at=? WHERE principal_id=? AND id=? AND revision=?",
        params![
            next.revision,
            next.streak,
            next.due_at,
            principal,
            current.id,
            current.revision
        ],
    )?;
    if changed != 1 {
        return Err(Error::Failure("card_review_changed"));
    }
    db.execute(
        "DELETE FROM ai_card_action WHERE principal_id=? AND received_at<?",
        params![principal, now - 90 * 86_400],
    )?;
    db.execute(
        "INSERT INTO ai_card_action(principal_id,operation_id,review_id,base_revision,recalled,received_at) VALUES(?,?,?,?,?,?)",
        params![principal, input.operation_id, current.id, current.revision, input.recalled, now],
    )?;
    Ok(next)
}

pub fn forms() -> serde_json::Value {
    serde_json::json!({
        "note": ["Thought", "Tags"],
        "reflection": ["Idea", "Reason", "Tags"],
        "card": ["Question", "Answer", "Tags"],
    })
}

fn title(text: &str, fallback: &str) -> String {
    let text = if text.is_empty() { fallback } else { text };
    utf16::take(text, 80).into_owned()
}

pub(crate) fn metadata_title(fields: &str) -> Option<String> {
    let object: HashMap<String, Box<RawValue>> = serde_json::from_str(fields).ok()?;
    let raw = object.get("title")?.get();
    match raw.as_bytes().first()? {
        b'"' => serde_json::from_str(raw).ok(),
        b'{' | b'[' => None,
        _ => Some(raw.to_owned()),
    }
}

fn body(text: String, full: bool) -> String {
    if full {
        text
    } else {
        utf16::take(&text, 360).into_owned()
    }
}

fn study_notes(
    db: &Connection,
    principal: &str,
    span: Span<'_>,
    full: bool,
    within: Option<&str>,
) -> rusqlite::Result<Vec<Entry>> {
    let Span { limit, before, after } = span;
    let kept = if within.is_some() {
        "AND EXISTS (SELECT 1 FROM reading_edition e JOIN json_each(?4) kept ON kept.value = e.series_id
            WHERE e.id = n.edition_id)"
    } else {
        ""
    };
    let entry = |r: &Row<'_>| {
        let body = utf16::trim(&r.get::<_, String>(2)?).to_owned();
        let first = utf16::lines(&body).first().map_or("", |l| utf16::trim(l));
        let first = utf16::trim(first.strip_prefix('#').unwrap_or(first));
        let fields: String = r.get(4)?;
        let book = (!fields.is_empty()).then(|| metadata_title(&fields)).flatten();
        Ok(Entry::study(
            r.get(0)?,
            title(first, UNTITLED),
            book.unwrap_or_else(|| UNKNOWN_BOOK.into()),
            r.get(1)?,
            self::body(body, full),
            r.get(3)?,
        ))
    };
    let mut notes = db.prepare_cached(&format!(
        "SELECT n.id, n.href, n.content, n.created_at, COALESCE(m.fields, '')
         FROM saved_study_note n LEFT JOIN edition_metadata m ON m.edition_id = n.edition_id
         WHERE n.principal_id = ?1 AND (n.created_at < ?2 OR (n.created_at = ?2 AND n.id > ?3)) {kept}
         ORDER BY n.created_at DESC, n.id LIMIT {limit}",
    ))?;
    match within {
        Some(kept) => notes
            .query_map(params![principal, before, after, kept], entry)?
            .collect(),
        None => notes.query_map(params![principal, before, after], entry)?.collect(),
    }
}

fn vault_notes(db: &Connection, principal: &str, span: Span<'_>, full: bool) -> rusqlite::Result<Vec<Entry>> {
    let Span { limit, before, after } = span;
    db.prepare_cached(&format!(
        "SELECT id, vault_path, content_markdown, created_at FROM legacy_markdown_note
         WHERE principal_id = ? AND status = 'imported' AND (created_at < ? OR (created_at = ? AND id > ?))
         ORDER BY created_at DESC, id LIMIT {limit}",
    ))?
    .query_map(params![principal, before, before, after], |r| {
        let path: String = r.get(1)?;
        let markdown = utf16::trim(&r.get::<_, String>(2)?).to_owned();
        let heading = utf16::lines(&markdown)
            .into_iter()
            .find(|l| utf16::trim(l).starts_with('#'))
            .map_or_else(
                || {
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    name.strip_suffix(".md").unwrap_or(name).to_owned()
                },
                |l| utf16::trim(utf16::trim(l).trim_start_matches('#')).to_owned(),
            );
        Ok(Entry::study(
            r.get(0)?,
            title(&heading, UNTITLED_IMPORT),
            IMPORTED.into(),
            path,
            body(markdown, full),
            r.get(3)?,
        ))
    })?
    .collect()
}

fn recent(db: &Connection, principal: &str, span: Span<'_>, within: Option<&str>) -> rusqlite::Result<Vec<Note>> {
    let Span { limit, before, after } = span;
    let kept = if within.is_some() {
        "AND book_id IN (SELECT value FROM json_each(?4))"
    } else {
        ""
    };
    let note = |r: &Row<'_>| notes::read(r).map(|(note, _)| note);
    let mut recent = db.prepare_cached(&format!(
        "SELECT {} FROM reader_note WHERE principal_id=?1 AND (updated_at < ?2 OR (updated_at = ?2 AND id > ?3)) {kept}
         ORDER BY updated_at DESC, id LIMIT {limit}",
        notes::COLUMNS
    ))?;
    match within {
        Some(kept) => recent
            .query_map(params![principal, before, after, kept], note)?
            .collect(),
        None => recent.query_map(params![principal, before, after], note)?.collect(),
    }
}

fn reviews(
    db: &Connection,
    principal: &str,
    own: &[Note],
    now: i64,
) -> rusqlite::Result<HashMap<(String, i32), Review>> {
    if own.is_empty() {
        return Ok(HashMap::new());
    }
    let slots = vec!["?"; own.len()].join(",");
    let mut args: Vec<&str> = vec![principal];
    args.extend(own.iter().map(|n| n.id.as_str()));
    db.prepare_cached(&format!(
        "SELECT * FROM ai_card_review WHERE principal_id=? AND note_id IN ({slots})"
    ))?
    .query_map(rusqlite::params_from_iter(args), |r| {
        Ok(((r.get("note_id")?, r.get("note_revision")?), review_read(r, now)?))
    })?
    .collect()
}

pub fn entries(db: &Connection, principal: &str, span: Span<'_>, now: i64, within: Within<'_>) -> Result<Vec<Entry>> {
    collect(db, principal, span, Some(now), within)
}

pub fn brief(db: &Connection, principal: &str, limit: i64, within: Within<'_>) -> Result<Vec<Entry>> {
    let span = Span {
        limit,
        before: i64::MAX,
        after: "",
    };
    collect(db, principal, span, None, within)
}

pub(crate) fn listed(within: Within<'_>) -> Option<String> {
    within.map(|books| serde_json::Value::from(books).to_string())
}

pub fn noted(db: &Connection, principal: &str) -> Result<Vec<Noted>> {
    Ok(db
        .prepare_cached(
            "SELECT book_id, edition_id FROM reader_note WHERE principal_id=?1
             UNION SELECT e.series_id, n.edition_id FROM saved_study_note n JOIN reading_edition e ON e.id=n.edition_id
                WHERE n.principal_id=?1",
        )?
        .query_map([principal], |r| {
            Ok(Noted {
                book: r.get(0)?,
                edition: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn collect(
    db: &Connection,
    principal: &str,
    span: Span<'_>,
    full: Option<i64>,
    within: Within<'_>,
) -> Result<Vec<Entry>> {
    let kept = listed(within);
    let mut out = study_notes(db, principal, span, full.is_some(), kept.as_deref())?;
    if within.is_none() {
        out.extend(vault_notes(db, principal, span, full.is_some())?);
    }
    let own = recent(db, principal, span, kept.as_deref())?;
    let mut titles: HashMap<String, Option<String>> = HashMap::new();
    for n in &own {
        if !titles.contains_key(&n.book_id) {
            let title: Option<String> = db
                .query_row_cached(
                    "SELECT title FROM catalog_book WHERE book_id=?
                     ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=copy_id) LIMIT 1",
                    [&n.book_id],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            titles.insert(n.book_id.clone(), title);
        }
    }
    let mut reviews = match full {
        Some(now) => reviews(db, principal, &own, now)?,
        None => HashMap::new(),
    };
    for n in own {
        let title = titles
            .get(&n.book_id)
            .cloned()
            .flatten()
            .unwrap_or_else(|| "A book".into());
        let review = reviews.remove(&(n.id.clone(), n.revision));
        out.push(Entry::own(n, title, review));
    }
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| utf16::compare(&a.id, &b.id))
    });
    out.truncate(usize::try_from(span.limit).unwrap_or(0));
    Ok(out)
}

pub fn notes_in_order(db: &Connection, principal: &str, book: &str) -> Result<Vec<NoteText>> {
    Ok(db
        .prepare_cached("SELECT quote, body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note.edition_id AND c.href=reader_note.href
                AND c.utf16_offset<=reader_note.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), edition_id, href, start_offset FROM reader_note WHERE principal_id=? AND book_id=? AND placement IS NOT 'left'
             ORDER BY reader_note.chapter IS NULL, reader_note.chapter, href, start_offset, created_at")?
        .query_map([principal, book], |r| {
            Ok(NoteText {
                quote: r.get(0)?,
                body: r.get(1)?,
                chapter: r.get(2)?,
                edition: r.get(3)?,
                href: r.get(4)?,
                start: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn note_counts(db: &Connection, principal: &str, book: &str) -> Result<Vec<(String, i32)>> {
    Ok(db
        .prepare_cached("SELECT href, COUNT(*) FROM reader_note WHERE principal_id = ? AND book_id = ? GROUP BY href")?
        .query_map([principal, book], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn recent_notes(db: &Connection, principal: &str, limit: i32) -> Result<Vec<Note>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT id, book_id, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note.edition_id AND c.href=reader_note.href
                AND c.utf16_offset<=reader_note.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), quote, body, created_at, updated_at, author FROM reader_note WHERE principal_id=?1
             AND book_id NOT IN (SELECT book_id FROM ai_private_book WHERE principal_id=?1)
             ORDER BY updated_at DESC, id LIMIT {limit}"
        ))?
        .query_map([principal], |r| {
            Ok(Note {
                id: r.get(0)?,
                book_id: r.get(1)?,
                href: String::new(),
                start: 0,
                end: 0,
                quote: r.get(3)?,
                body: r.get(4)?,
                chapter: r.get(2)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
                placement: None,
                revision: 1,
                author: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn cards(db: &Connection, principal: &str, due: bool, limit: i32, now: i64) -> Result<Vec<Card>> {
    let most = (limit * 4).min(400);
    Ok(db
        .prepare_cached(&format!(
            "SELECT n.id, n.book_id, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=n.edition_id AND c.href=n.href
                AND c.utf16_offset<=n.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), n.quote, n.body, c.streak, c.due_at FROM ai_card_review c
             JOIN reader_note n ON n.id=c.note_id AND n.principal_id=c.principal_id
             WHERE c.principal_id=?1 AND (?2 = 0 OR c.due_at<=?3)
             AND n.book_id NOT IN (SELECT book_id FROM ai_private_book WHERE principal_id=?1)
             ORDER BY c.due_at, n.id LIMIT {most}"
        ))?
        .query_map(params![principal, i32::from(due), now], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn notes_due(db: &Connection, principal: &str, book: &str, now: i64) -> Result<Vec<String>> {
    let book = crate::works::canonical(db, book)?;
    Ok(db
        .prepare_cached(
            "SELECT n.id FROM ai_card_review c JOIN reader_note n ON n.id=c.note_id AND n.principal_id=c.principal_id
             WHERE c.principal_id=?1 AND c.due_at<=?3
                AND (n.book_id=?2 OR n.book_id IN (SELECT alias FROM work_alias WHERE work_id=?2))",
        )?
        .query_map(params![principal, book, now], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn book_of_review(db: &Connection, principal: &str, review: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT n.book_id FROM ai_card_review c JOIN reader_note n ON n.id=c.note_id
             WHERE c.principal_id=? AND c.id=?",
            [principal, review],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn cards_due(db: &Connection, principal: &str, now: i64, within: Within<'_>) -> Result<i64> {
    let Some(kept) = listed(within) else {
        return Ok(db.query_row_cached(
            "SELECT count(*) FROM ai_card_review WHERE principal_id=? AND due_at<=?",
            params![principal, now],
            |r| r.get(0),
        )?);
    };
    Ok(db.query_row_cached(
        "SELECT count(*) FROM ai_card_review c WHERE c.principal_id=?1 AND c.due_at<=?2
            AND EXISTS (SELECT 1 FROM reader_note n JOIN json_each(?3) kept ON kept.value=n.book_id WHERE n.id=c.note_id)",
        params![principal, now, kept],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_cards_and_reads_titles() {
        let card = Review {
            id: "a".into(),
            revision: 2,
            streak: 4,
            due_at: 0,
            due: true,
        };
        let next = review_after(&card, true, 100);
        assert_eq!(
            (next.revision, next.streak, next.due_at, next.due),
            (3, 5, 100 + 30 * 86_400, false)
        );
        assert_eq!(review_after(&card, false, 100).due_at, 700);
        assert_eq!(metadata_title(r#"{"title":"Dune"}"#).as_deref(), Some("Dune"));
        assert_eq!(metadata_title(r#"{"title":null}"#).as_deref(), Some("null"));
        assert_eq!(metadata_title(r#"{"title":1e5}"#).as_deref(), Some("1e5"));
        assert_eq!(metadata_title(r#"{"title":{"a":1}}"#), None);
        assert_eq!(metadata_title("[1]"), None);
    }
}
