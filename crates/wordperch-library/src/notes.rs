//! A reader's notes and highlights once they are made: editing, revisions and restoring one, deleting, placing a
//! note whose passage a new file lost, leaving it unplaced, and dropping a TV's draft (Kotlin `ReaderNoteStore`,
//! `NoteSuggestionStore.revisions`/`restore`, `NoteCarryOver.place`/`leave`, `Library.newestEdition`).
//!
//! Making a note stays in Kotlin: it may prepare the book first. Every function here takes the caller's
//! transaction. The `card_created` and `card_changed` triggers keep flashcard reviews in step with the notes, and
//! deleting a note removes its reviews through the foreign keys, so the connection must have them on.

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

/// `ReaderNote`, in Kotlin's field order. Offsets are UTF-16 code units in the note's edition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    pub created_at: i64,
    pub updated_at: i64,
    /// `None` while the note sits on its book's text; `review` when a new file lost its passage, `left` once the
    /// reader leaves it unplaced.
    #[serde(default)]
    pub placement: Option<String>,
    #[serde(default = "first_revision")]
    pub revision: i32,
}

const fn first_revision() -> i32 {
    1
}

impl Note {
    /// The note as Kotlin stores it inside other JSON (`encodeDefaults = false`): no `chapter` or `placement` when
    /// there is none, no `revision` while it is 1.
    pub fn stored(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        out.insert("id".into(), self.id.clone().into());
        out.insert("bookId".into(), self.book_id.clone().into());
        out.insert("href".into(), self.href.clone().into());
        out.insert("start".into(), self.start.into());
        out.insert("end".into(), self.end.into());
        out.insert("quote".into(), self.quote.clone().into());
        out.insert("body".into(), self.body.clone().into());
        if let Some(chapter) = self.chapter {
            out.insert("chapter".into(), chapter.into());
        }
        out.insert("createdAt".into(), self.created_at.into());
        out.insert("updatedAt".into(), self.updated_at.into());
        if let Some(placement) = &self.placement {
            out.insert("placement".into(), placement.clone().into());
        }
        if self.revision != 1 {
            out.insert("revision".into(), self.revision.into());
        }
        serde_json::Value::Object(out)
    }
}

pub(crate) const COLUMNS: &str = "id, book_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, placement, revision, edition_id";

/// A row of [`COLUMNS`]: the note and the edition its offsets belong to.
pub(crate) fn read(r: &Row<'_>) -> rusqlite::Result<(Note, String)> {
    Ok((
        Note {
            id: r.get(0)?,
            book_id: r.get(1)?,
            href: r.get(2)?,
            start: r.get(3)?,
            end: r.get(4)?,
            quote: r.get(5)?,
            body: r.get(6)?,
            chapter: r.get(7)?,
            created_at: r.get(8)?,
            updated_at: r.get(9)?,
            placement: r.get(10)?,
            revision: r.get(11)?,
        },
        r.get(12)?,
    ))
}

/// One of the reader's notes, with the edition its offsets belong to.
pub fn one(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<(Note, String)>> {
    db.query_row(
        &format!("SELECT {COLUMNS} FROM reader_note WHERE id=? AND principal_id=?"),
        [id, principal],
        read,
    )
    .optional()
}

/// The reader's notes on `book`, in reading order.
pub fn for_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Vec<Note>> {
    db.prepare(&format!(
        "SELECT {COLUMNS} FROM reader_note WHERE principal_id=? AND book_id=? ORDER BY href, start_offset"
    ))?
    .query_map([principal, book], |r| read(r).map(|(note, _)| note))?
    .collect()
}

fn snapshot(
    db: &Connection,
    principal: &str,
    note: &Note,
    edition: &str,
    reason: &str,
    absorbed: Option<&str>,
    at: i64,
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            note.id,
            note.revision,
            principal,
            edition,
            note.href,
            note.start,
            note.end,
            note.quote,
            note.body,
            note.chapter,
            reason,
            absorbed,
            at
        ],
    )?;
    Ok(())
}

/// Writes `after` as the next revision of `before`, keeping `before` first if it never was, so history starts from
/// the note as it was made. `absorbed` is a note a merge took in, kept whole with this revision.
#[allow(clippy::too_many_arguments)]
pub fn commit(
    db: &Connection,
    principal: &str,
    before: &Note,
    edition: &str,
    after: &Note,
    reason: &str,
    now: i64,
    absorbed: Option<&str>,
) -> Result<Note> {
    let first = if before.revision == 1 { "created" } else { "edit" };
    snapshot(db, principal, before, edition, first, None, before.updated_at)?;
    let next = Note {
        revision: before.revision + 1,
        updated_at: now,
        ..after.clone()
    };
    let changed = db.execute(
        "UPDATE reader_note SET href=?, start_offset=?, end_offset=?, quote=?, body=?, chapter=?, revision=?, updated_at=?
         WHERE id=? AND principal_id=? AND revision=?",
        params![
            next.href,
            next.start,
            next.end,
            next.quote,
            next.body,
            next.chapter,
            next.revision,
            now,
            before.id,
            principal,
            before.revision
        ],
    )?;
    if changed == 0 {
        return Err(Error::Failure("note_changed"));
    }
    snapshot(db, principal, &next, edition, reason, absorbed, now)?;
    Ok(next)
}

/// The reader's new words for a note, as its next revision. With `expected`, a note another device changed since
/// is refused (`note_changed`); the same words again make no new revision, whatever `expected` says.
pub fn change(db: &Connection, principal: &str, id: &str, body: &str, now: i64, expected: Option<i32>) -> Result<Note> {
    if kotlin::utf16_len(body) > 8000 || body.contains('\0') {
        return Err(Error::Failure("invalid_note"));
    }
    let (note, edition) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    let body = kotlin::trim(body);
    if note.body == body {
        return Ok(note);
    }
    if expected.is_some_and(|e| e != note.revision) {
        return Err(Error::Failure("note_changed"));
    }
    let after = Note {
        body: body.to_owned(),
        ..note.clone()
    };
    commit(db, principal, &note, &edition, &after, "edit", now, None)
}

/// Deletes a note with its history, the notes merged into it and its open suggestions. A note that isn't the
/// reader's is `note_not_found`, after the deletes (which the caller's transaction then undoes, as Kotlin's does).
pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
    let gone = db.execute("DELETE FROM reader_note WHERE id=? AND principal_id=?", [id, principal])?;
    for (table, column) in [
        ("reader_note_revision", "note_id"),
        ("reader_note_absorbed", "into_id"),
        ("note_suggestion", "note_id"),
    ] {
        db.execute(
            &format!("DELETE FROM {table} WHERE {column}=? AND principal_id=?"),
            [id, principal],
        )?;
    }
    if gone == 0 {
        return Err(Error::Failure("note_not_found"));
    }
    Ok(())
}

/// Drops a TV's draft. A draft that isn't there is no error.
pub fn discard_draft(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM note_draft WHERE id=? AND principal_id=?", [id, principal])?;
    Ok(())
}

/// `NoteRevision`, in Kotlin's field order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub revision: i32,
    pub body: String,
    pub quote: String,
    pub chapter: Option<i32>,
    pub reason: String,
    pub created_at: i64,
    pub current: bool,
    pub merged: Option<String>,
}

/// `NoteRevisions`.
#[derive(Debug, Clone, Serialize)]
pub struct Revisions {
    pub revisions: Vec<Revision>,
}

/// A note a merge took in, as a revision keeps it (`Absorbed`).
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Absorbed {
    pub note: Note,
    pub edition: String,
}

impl Absorbed {
    /// As Kotlin stores it: `{"note":…,"edition":…}` without default values.
    pub(crate) fn stored(note: &Note, edition: &str) -> String {
        serde_json::json!({ "note": note.stored(), "edition": edition }).to_string()
    }
}

/// Every revision of a note, newest first (at most 200). A note never changed has one, made up from the note.
pub fn revisions(db: &Connection, principal: &str, id: &str) -> Result<Revisions> {
    let (note, _) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    let kept = db
        .prepare(
            "SELECT revision, body, quote, chapter, reason, created_at, absorbed FROM reader_note_revision
             WHERE note_id=? AND principal_id=? ORDER BY revision DESC LIMIT 200",
        )?
        .query_map([id, principal], |r| {
            let absorbed: Option<String> = r.get(6)?;
            Ok(Revision {
                revision: r.get(0)?,
                body: r.get(1)?,
                quote: r.get(2)?,
                chapter: r.get(3)?,
                reason: r.get(4)?,
                created_at: r.get(5)?,
                current: false,
                merged: absorbed
                    .and_then(|a| serde_json::from_str::<Absorbed>(&a).ok())
                    .map(|a| {
                        if kotlin::is_blank(&a.note.body) {
                            a.note.quote
                        } else {
                            a.note.body
                        }
                    }),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let revisions = if kept.iter().any(|r| r.revision == note.revision) {
        kept.into_iter()
            .map(|r| Revision {
                current: r.revision == note.revision,
                ..r
            })
            .collect()
    } else {
        let made = Revision {
            revision: note.revision,
            body: note.body,
            quote: note.quote,
            chapter: note.chapter,
            reason: "created".into(),
            created_at: note.updated_at,
            current: true,
            merged: None,
        };
        std::iter::once(made).chain(kept).collect()
    };
    Ok(Revisions { revisions })
}

/// Restores an earlier revision as a new one. Its passage comes back too while the note is on the same edition, and
/// a note merged in after that revision becomes its own note again.
pub fn restore(db: &Connection, principal: &str, id: &str, revision: i32, expected: i32, now: i64) -> Result<Note> {
    let (note, edition) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    if expected != note.revision {
        return Err(Error::Failure("note_changed"));
    }
    if revision == note.revision {
        return Ok(note);
    }
    let target = db
        .query_row(
            "SELECT edition_id, href, start_offset, end_offset, quote, body, chapter FROM reader_note_revision
             WHERE note_id=? AND principal_id=? AND revision=?",
            params![id, principal, revision],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Note {
                        href: r.get(1)?,
                        start: r.get(2)?,
                        end: r.get(3)?,
                        quote: r.get(4)?,
                        body: r.get(5)?,
                        chapter: r.get(6)?,
                        ..note.clone()
                    },
                ))
            },
        )
        .optional()?
        .ok_or(Error::Failure("note_revision_not_found"))?;
    let absorbed = db
        .prepare(
            "SELECT absorbed FROM reader_note_revision WHERE note_id=? AND principal_id=? AND revision>? AND absorbed IS NOT NULL",
        )?
        .query_map(params![id, principal, revision], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for stored in absorbed {
        let a: Absorbed =
            serde_json::from_str(&stored).map_err(|_| Error::Internal("a merged note's record didn't read"))?;
        unabsorb(db, principal, &a)?;
    }
    let (target_edition, target) = target;
    let after = if target_edition == edition {
        target
    } else {
        Note {
            body: target.body,
            ..note.clone()
        }
    };
    commit(db, principal, &note, &edition, &after, "restore", now, None)
}

/// A merged note back as its own, as it was when it was merged.
fn unabsorb(db: &Connection, principal: &str, a: &Absorbed) -> Result<()> {
    if one(db, principal, &a.note.id)?.is_some() {
        return Ok(());
    }
    let n = &a.note;
    db.execute(
        "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, revision)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            n.id,
            principal,
            n.book_id,
            a.edition,
            n.href,
            n.start,
            n.end,
            n.quote,
            n.body,
            n.chapter,
            n.created_at,
            n.updated_at,
            n.revision
        ],
    )?;
    db.execute(
        "DELETE FROM reader_note_absorbed WHERE id=? AND principal_id=?",
        [&n.id, principal],
    )?;
    Ok(())
}

/// The book a note is on, whoever's it is.
pub fn book_of(db: &Connection, note: &str) -> Result<String> {
    db.query_row("SELECT book_id FROM reader_note WHERE id=?", [note], |r| r.get(0))
        .optional()?
        .ok_or(Error::Failure("note_not_found"))
}

/// The edition of `book` `principal` reads: the one with their latest saved place, since a book can have an
/// edition in each library, else the newest prepared one.
pub fn newest_edition(db: &Connection, book: &str, principal: &str) -> rusqlite::Result<Option<String>> {
    let latest = db
        .query_row(
            "SELECT c.edition_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.principal_id=? AND e.series_id=? ORDER BY c.saved_at DESC LIMIT 1",
            [principal, book],
            |r| r.get(0),
        )
        .optional()?;
    if latest.is_some() {
        return Ok(latest);
    }
    db.query_row(
        "SELECT id FROM reading_edition WHERE series_id=? ORDER BY rowid DESC LIMIT 1",
        [book],
        |r| r.get(0),
    )
    .optional()
}

/// Sections shorter than this are front or back matter, not chapters (Kotlin `CHAPTER_MIN_CHARS`).
const CHAPTER_MIN_CHARS: i64 = 1000;

/// The chapter `href` is in, counting chapter-length sections from 1 in spine order, as Kotlin's
/// `readingPosition(…).chapter` does; `None` for a section the edition doesn't have. SQLite measures the sections.
pub fn chapter(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<i32>> {
    let sections = db
        .prepare("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0)))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !sections.iter().any(|(h, _)| h == href) {
        return Ok(None);
    }
    let mut chapter = 0;
    for (h, length) in &sections {
        if *length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if h == href {
            break;
        }
    }
    Ok(Some(chapter.max(1)))
}

/// A section's text in an edition, `""` for one stored empty, `None` when the edition hasn't it.
pub fn section(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .map(Option::unwrap_or_default))
}

fn owned(db: &Connection, principal: &str, note: &str) -> Result<()> {
    let owner: Option<String> = db
        .query_row("SELECT principal_id FROM reader_note WHERE id=?", [note], |r| r.get(0))
        .optional()?;
    if owner.as_deref() == Some(principal) {
        Ok(())
    } else {
        Err(Error::Failure("note_not_found"))
    }
}

/// `NotePlace`: the passage of the reader's edition a note goes on.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// Whether `[start, end)` lies on whole characters of `text` (Kotlin `validOffsets`): no surrogate pair cut.
fn valid_offsets(units: &[u16], start: usize, end: usize) -> bool {
    let boundary = |at: usize| {
        at == 0
            || at == units.len()
            || !((0xD800..=0xDBFF).contains(&units[at - 1]) && (0xDC00..=0xDFFF).contains(&units[at]))
    };
    start <= end && end <= units.len() && boundary(start) && boundary(end)
}

/// Puts a note on a passage of `edition` the reader chose; its quote becomes that passage. No new revision.
pub fn place(db: &Connection, principal: &str, note: &str, edition: &str, spot: &Place, now: i64) -> Result<Note> {
    owned(db, principal, note)?;
    let text = section(db, edition, &spot.href)?.ok_or(Error::Failure("invalid_note"))?;
    let units: Vec<u16> = text.encode_utf16().collect();
    let (Ok(start), Ok(end)) = (usize::try_from(spot.start), usize::try_from(spot.end)) else {
        return Err(Error::Failure("invalid_note"));
    };
    if end <= start || end > units.len() || end - start > 20_000 || !valid_offsets(&units, start, end) {
        return Err(Error::Failure("invalid_note"));
    }
    let passage = kotlin::from_units(&units[start..end]);
    let quote = kotlin::take(kotlin::trim(&passage), 4000).into_owned();
    if kotlin::is_blank(&quote) {
        return Err(Error::Failure("invalid_note"));
    }
    let chapter = chapter(db, edition, &spot.href)?;
    db.execute(
        "UPDATE reader_note SET edition_id=?, href=?, start_offset=?, end_offset=?, quote=COALESCE(?, quote), chapter=?, placement=NULL, updated_at=?
         WHERE id=?",
        params![edition, spot.href, spot.start, spot.end, quote, chapter, now, note],
    )?;
    let book = book_of(db, note)?;
    for_book(db, principal, &book)?
        .into_iter()
        .find(|n| n.id == note)
        .ok_or(Error::Failure("note_not_found"))
}

/// Leaves a note without a place: it stays in the notebook with its old passage and highlights nothing.
pub fn leave(db: &Connection, principal: &str, note: &str) -> Result<()> {
    owned(db, principal, note)?;
    db.execute("UPDATE reader_note SET placement='left' WHERE id=?", [note])?;
    Ok(())
}

/// A note started on a paired TV, to finish on another device (`NoteDraft`, every field written).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    pub from_device: Option<String>,
    pub created_at: i64,
}

/// The reader's newest 50 drafts, newest first (`ReaderNoteStore.drafts`).
pub fn drafts(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Draft>> {
    db.prepare(
        "SELECT id, book_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at FROM note_draft WHERE principal_id=? ORDER BY created_at DESC LIMIT 50",
    )?
    .query_map([principal], |r| {
        Ok(Draft {
            id: r.get(0)?,
            book_id: r.get(1)?,
            href: r.get(2)?,
            start: r.get(3)?,
            end: r.get(4)?,
            quote: r.get(5)?,
            body: r.get(6)?,
            chapter: r.get(7)?,
            from_device: r.get(8)?,
            created_at: r.get(9)?,
        })
    })?
    .collect()
}
