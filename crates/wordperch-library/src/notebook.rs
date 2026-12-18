//! The reader's notebook and flashcard reviews (Kotlin `loadDisplayNotes`, `readerNoteCard`, `CardReviews`,
//! `CardReview.after`): saved study notes, notes imported from a vault and the reader's own highlights and notes,
//! newest first, each flashcard with its review; and grading a card on the server's schedule.
//!
//! A review's ID is SQLite's random value, renewed by a trigger each time its note changes, so an edit starts the
//! card's schedule again.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

use crate::notes::{self, Note};

/// `CardReview`: where a flashcard is in its schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub revision: i32,
    pub streak: i32,
    pub due_at: i64,
    pub due: bool,
}

impl Review {
    fn read(r: &Row<'_>, now: i64) -> rusqlite::Result<Self> {
        let due_at: i64 = r.get("due_at")?;
        Ok(Self {
            id: r.get("id")?,
            revision: r.get("revision")?,
            streak: r.get("streak")?,
            due_at,
            due: due_at <= now,
        })
    }

    /// Days until a card recalled now comes back.
    const fn days_if_recalled(&self) -> i64 {
        match self.streak {
            0 => 1,
            1 => 3,
            2 => 7,
            3 => 14,
            _ => 30,
        }
    }

    /// The schedule after a grade: recalled cards come back later each time, a missed one in ten minutes.
    fn after(&self, recalled: bool, now: i64) -> Self {
        Self {
            id: self.id.clone(),
            revision: self.revision + 1,
            streak: if recalled { (self.streak + 1).min(5) } else { 0 },
            due_at: now
                + if recalled {
                    self.days_if_recalled() * 86_400
                } else {
                    600
                },
            due: false,
        }
    }
}

/// `CardGrade`: one grade, kept on a device while it is offline, so it carries its own operation ID.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Grade {
    pub review_id: String,
    pub revision: i32,
    pub recalled: bool,
    pub operation_id: String,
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

/// Grades a card, inside the reader's write transaction. The same grade sent again (a lost reply, another device)
/// returns the card as it is; an operation ID reused for another grade is refused.
pub fn grade(db: &Connection, principal: &str, input: &Grade, now: i64) -> Result<Review> {
    if !operation_id(&input.operation_id) || !hex_id(&input.review_id) || !(0..i32::MAX).contains(&input.revision) {
        return Err(Error::Failure("invalid_card_grade"));
    }
    let current = db
        .query_row(
            "SELECT * FROM ai_card_review WHERE principal_id=? AND id=?",
            [principal, &input.review_id],
            |r| Review::read(r, now),
        )
        .optional()?
        .ok_or(Error::Failure("note_not_found"))?;
    let seen = db
        .query_row(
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
    let next = current.after(input.recalled, now);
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

/// `DisplayCinemaNote`, in Kotlin's field order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub book_title: String,
    pub chapter: String,
    pub body: String,
    pub created_at: i64,
    pub kind: &'static str,
    pub quote: Option<String>,
    pub book_id: Option<String>,
    pub href: Option<String>,
    pub revision: Option<i32>,
    pub review: Option<Review>,
    pub placement: Option<String>,
}

impl Entry {
    fn study(id: String, title: String, book_title: String, chapter: String, body: String, created_at: i64) -> Self {
        Self {
            id,
            title,
            book_title,
            chapter,
            body,
            created_at,
            kind: "study",
            quote: None,
            book_id: None,
            href: None,
            revision: None,
            review: None,
            placement: None,
        }
    }

    /// A reader's highlight or note as the Notebook lists it.
    fn own(n: Note, book_title: String, review: Option<Review>) -> Self {
        let chapter = n.chapter.map(|c| format!("Chapter {c}"));
        Self {
            title: chapter.clone().unwrap_or_else(|| "Highlight".into()),
            chapter: chapter.unwrap_or_else(|| n.href.clone()),
            book_title,
            created_at: n.updated_at,
            kind: if kotlin::is_blank(&n.body) { "highlight" } else { "note" },
            href: n.placement.is_none().then(|| format!("{}#{}", n.href, n.start)),
            revision: Some(n.revision),
            review,
            placement: n.placement,
            quote: Some(n.quote),
            book_id: Some(n.book_id),
            body: n.body,
            id: n.id,
        }
    }
}

/// `NotebookPage`.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub notes: Vec<Entry>,
    pub more: bool,
    /// The note forms, on a reader's first page only; `{}` otherwise.
    pub forms: serde_json::Value,
}

/// The note forms a reader's app offers (Kotlin `ReadingUi.forms`), in Kotlin's order.
pub fn forms() -> serde_json::Value {
    serde_json::json!({
        "note": ["Thought", "Tags"],
        "reflection": ["Idea", "Reason", "Tags"],
        "card": ["Question", "Answer", "Tags"],
    })
}

/// `text`, or `fallback` when it is empty, cut to 80 UTF-16 units as a title.
fn title(text: &str, fallback: &str) -> String {
    let text = if text.is_empty() { fallback } else { text };
    kotlin::take(text, 80).into_owned()
}

/// The `title` of an edition's metadata, as Kotlin's `jsonPrimitive.content` reads it: a string's text, any other
/// primitive's JSON (`null` included); nothing for an object, an array or JSON that doesn't parse.
fn metadata_title(fields: &str) -> Option<String> {
    let object: HashMap<String, Box<RawValue>> = serde_json::from_str(fields).ok()?;
    let raw = object.get("title")?.get();
    match raw.as_bytes().first()? {
        b'"' => serde_json::from_str(raw).ok(),
        b'{' | b'[' => None,
        _ => Some(raw.to_owned()),
    }
}

/// A study or vault note's body: whole in the Notebook, the first 360 UTF-16 units on Home.
fn body(text: String, full: bool) -> String {
    if full {
        text
    } else {
        kotlin::take(&text, 360).into_owned()
    }
}

fn study_notes(db: &Connection, principal: &str, page: (i64, i64, &str), full: bool) -> rusqlite::Result<Vec<Entry>> {
    let (limit, before, after) = page;
    db.prepare(
        "SELECT n.id, n.href, n.content, n.created_at, COALESCE(m.fields, '')
         FROM saved_study_note n LEFT JOIN edition_metadata m ON m.edition_id = n.edition_id
         WHERE n.principal_id = ? AND (n.created_at < ? OR (n.created_at = ? AND n.id > ?))
         ORDER BY n.created_at DESC, n.id LIMIT ?",
    )?
    .query_map(params![principal, before, before, after, limit], |r| {
        let body = kotlin::trim(&r.get::<_, String>(2)?).to_owned();
        let first = kotlin::lines(&body).first().map_or("", |l| kotlin::trim(l));
        let first = kotlin::trim(first.strip_prefix('#').unwrap_or(first));
        let fields: String = r.get(4)?;
        let book = (!fields.is_empty()).then(|| metadata_title(&fields)).flatten();
        Ok(Entry::study(
            r.get(0)?,
            title(first, "Study note"),
            book.unwrap_or_else(|| "Saved study note".into()),
            r.get(1)?,
            self::body(body, full),
            r.get(3)?,
        ))
    })?
    .collect()
}

fn vault_notes(db: &Connection, principal: &str, page: (i64, i64, &str), full: bool) -> rusqlite::Result<Vec<Entry>> {
    let (limit, before, after) = page;
    db.prepare(
        "SELECT id, vault_path, content_markdown, created_at FROM legacy_markdown_note
         WHERE principal_id = ? AND status = 'imported' AND (created_at < ? OR (created_at = ? AND id > ?))
         ORDER BY created_at DESC, id LIMIT ?",
    )?
    .query_map(params![principal, before, before, after, limit], |r| {
        let path: String = r.get(1)?;
        let markdown = kotlin::trim(&r.get::<_, String>(2)?).to_owned();
        let heading = kotlin::lines(&markdown)
            .into_iter()
            .find(|l| kotlin::trim(l).starts_with('#'))
            .map_or_else(
                || {
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    name.strip_suffix(".md").unwrap_or(name).to_owned()
                },
                |l| kotlin::trim(kotlin::trim(l).trim_start_matches('#')).to_owned(),
            );
        Ok(Entry::study(
            r.get(0)?,
            title(&heading, "Note"),
            "Vault note".into(),
            path,
            body(markdown, full),
            r.get(3)?,
        ))
    })?
    .collect()
}

/// The reader's own notes, most recently changed first (Kotlin `ReaderNoteStore.recent`).
fn recent(db: &Connection, principal: &str, limit: i64, before: i64, after: &str) -> rusqlite::Result<Vec<Note>> {
    db.prepare(&format!(
        "SELECT {} FROM reader_note WHERE principal_id=? AND (updated_at < ? OR (updated_at = ? AND id > ?))
         ORDER BY updated_at DESC, id LIMIT ?",
        notes::COLUMNS
    ))?
    .query_map(params![principal, before, before, after, limit], |r| {
        notes::read(r).map(|(n, _)| n)
    })?
    .collect()
}

/// The reviews of the flashcards among `own`, by note and the note's revision they belong to.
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
    db.prepare(&format!(
        "SELECT * FROM ai_card_review WHERE principal_id=? AND note_id IN ({slots})"
    ))?
    .query_map(rusqlite::params_from_iter(args), |r| {
        Ok(((r.get("note_id")?, r.get("note_revision")?), Review::read(r, now)?))
    })?
    .collect()
}

/// Up to `limit` notebook entries changed before `before` (or at it, with an ID after `after`), newest first, ties
/// by ID; each of the reader's flashcards with its review.
pub fn entries(db: &Connection, principal: &str, limit: i64, before: i64, after: &str, now: i64) -> Result<Vec<Entry>> {
    collect(db, principal, (limit, before, after), Some(now))
}

/// The newest notebook entries as Home lists them (`loadDisplayNotes` without `full`): study and vault notes cut to
/// 360 characters, and no reviews.
pub fn brief(db: &Connection, principal: &str, limit: i64) -> Result<Vec<Entry>> {
    collect(db, principal, (limit, i64::MAX, ""), None)
}

/// `loadDisplayNotes`; `full` (with the time reviews are due against) for the Notebook.
fn collect(db: &Connection, principal: &str, page: (i64, i64, &str), full: Option<i64>) -> Result<Vec<Entry>> {
    let (limit, before, after) = page;
    let mut out = study_notes(db, principal, page, full.is_some())?;
    out.extend(vault_notes(db, principal, page, full.is_some())?);
    let own = recent(db, principal, limit, before, after)?;
    let mut titles: HashMap<String, Option<String>> = HashMap::new();
    for n in &own {
        if !titles.contains_key(&n.book_id) {
            let title: Option<String> = db
                .query_row(
                    "SELECT title FROM catalog_book WHERE book_id=? LIMIT 1",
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
            .then_with(|| kotlin::compare(&a.id, &b.id))
    });
    out.truncate(usize::try_from(limit).unwrap_or(0));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_and_titles_as_kotlin() {
        let card = Review {
            id: "a".into(),
            revision: 2,
            streak: 4,
            due_at: 0,
            due: true,
        };
        let next = card.after(true, 100);
        assert_eq!(
            (next.revision, next.streak, next.due_at, next.due),
            (3, 5, 100 + 30 * 86_400, false)
        );
        assert_eq!(card.after(false, 100).due_at, 700);
        assert_eq!(metadata_title(r#"{"title":"Dune"}"#).as_deref(), Some("Dune"));
        assert_eq!(metadata_title(r#"{"title":null}"#).as_deref(), Some("null"));
        assert_eq!(metadata_title(r#"{"title":1e5}"#).as_deref(), Some("1e5"));
        assert_eq!(metadata_title(r#"{"title":{"a":1}}"#), None);
        assert_eq!(metadata_title("[1]"), None);
    }
}
