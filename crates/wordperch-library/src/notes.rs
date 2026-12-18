//! A reader's notes and highlights once they are made: editing, revisions and restoring one, deleting, placing a
//! note whose passage a new file lost, leaving it unplaced, and dropping a TV's draft (Kotlin `ReaderNoteStore`,
//! `NoteSuggestionStore.revisions`/`restore`, `NoteCarryOver.place`/`leave`, `Library.newestEdition`).
//!
//! Making a note or a TV's draft is here too ([`insert`], [`save_draft`]); the caller has found the edition first,
//! which the server may prepare (M6). Every function here takes the caller's transaction. The `card_created` and `card_changed` triggers keep flashcard reviews in step with the notes, and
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
             WHERE c.principal_id=? AND e.series_id=? ORDER BY (e.text_version = 'wp-pdf-text-1'), c.saved_at DESC LIMIT 1",
            [principal, book],
            |r| r.get(0),
        )
        .optional()?;
    if latest.is_some() {
        return Ok(latest);
    }
    db.query_row(
        "SELECT e.id FROM reading_edition e WHERE e.series_id=? ORDER BY (e.text_version = 'wp-pdf-text-1'), e.rowid DESC LIMIT 1",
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

/// `ReaderNoteInput`, read as strictly as Kotlin's `Json` reads it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub quote: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    /// Chosen by the device, so a note saved again after a lost reply is kept once.
    #[serde(default)]
    pub id: Option<String>,
}

/// Kotlin's `noteId`: a UUID in lower-case hex.
fn note_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// `ReaderNoteStore.validate`: a passage of 1 to 20,000 units in a section named in at most 1,024, a quote, words of
/// at most 8,000 and no NUL; `invalid_note` otherwise.
pub fn validate(input: &Input) -> Result<()> {
    let span_ok = input.start >= 0 && input.end > input.start && input.end - input.start <= 20_000;
    let ok = (1..=1024).contains(&kotlin::utf16_len(&input.href))
        && span_ok
        && !kotlin::is_blank(&input.quote)
        && kotlin::utf16_len(&input.quote) <= 4000
        && kotlin::utf16_len(&input.body) <= 8000
        && !input.body.contains('\0')
        && !input.quote.contains('\0')
        && input.id.as_deref().is_none_or(note_id);
    if ok {
        Ok(())
    } else {
        Err(Error::Failure("invalid_note"))
    }
}

/// How long a section of an edition is, in UTF-16 units; `None` when the edition hasn't it (`sectionLength`).
pub fn section_length(db: &Connection, edition: &str, href: &str) -> rusqlite::Result<Option<usize>> {
    Ok(section(db, edition, href)?.map(|text| kotlin::utf16_len(&text)))
}

/// The edition a reader's new note or bookmark goes on (`loadEditionSummaries`' choice): the one with their saved
/// place, else the newest. `None` when the book has no edition yet, which the caller may prepare.
pub fn edition_for(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT e.id FROM reading_edition e
         LEFT JOIN edition_metadata m ON m.edition_id = e.id
         LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
         WHERE e.series_id = ?
         ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC, e.rowid DESC
         LIMIT 1",
        [principal, book],
        |r| r.get(0),
    )
    .optional()
}

/// Whether the book has any edition at all, anyone's.
pub fn has_edition(db: &Connection, book: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM reading_edition WHERE series_id=? LIMIT 1",
            [book],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Saves a new note on `edition` (`ReaderNoteStore.insert`). An ID the reader used already answers with that note;
/// another reader's is `invalid_note`; one a merge took in answers with the note it went into. A note saved with a
/// draft's ID finishes the draft. Automations hear of it, unless the book is private.
pub fn insert(db: &Connection, principal: &str, book: &str, edition: &str, input: &Input, now: i64) -> Result<Note> {
    insert_as(db, principal, book, edition, input, now, true)
}

/// [`insert`] without telling automations (`emit = false`): a note an archive import puts back.
pub fn insert_quietly(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    input: &Input,
    now: i64,
) -> Result<Note> {
    insert_as(db, principal, book, edition, input, now, false)
}

fn insert_as(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    input: &Input,
    now: i64,
    emit: bool,
) -> Result<Note> {
    if let Some(id) = &input.id {
        let owner: Option<String> = db
            .query_row("SELECT principal_id FROM reader_note WHERE id=?", [id], |r| r.get(0))
            .optional()?;
        if owner.as_deref() == Some(principal) {
            let stored = db.query_row(&format!("SELECT {COLUMNS} FROM reader_note WHERE id=?"), [id], read)?;
            return Ok(stored.0);
        }
        if owner.is_some() {
            return Err(Error::Failure("invalid_note"));
        }
        let into: Option<String> = db
            .query_row(
                "SELECT into_id FROM reader_note_absorbed WHERE id=? AND principal_id=?",
                [id, principal],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(into) = into
            && let Some((found, _)) = one(db, principal, &into)?
        {
            return Ok(found);
        }
    }
    let id = match &input.id {
        Some(id) => id.clone(),
        None => wordperch_accounts::uuid()?,
    };
    discard_draft(db, principal, &id)?;
    let (quote, body) = (kotlin::trim(&input.quote), kotlin::trim(&input.body));
    db.execute(
        "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
        params![id, principal, book, edition, input.href, input.start, input.end, quote, body, input.chapter, now, now],
    )?;
    if emit {
        let kind = if kotlin::is_blank(&input.body) {
            crate::events::HIGHLIGHT_CREATED
        } else {
            crate::events::NOTE_CREATED
        };
        let data = serde_json::json!({ "note": id }).to_string();
        crate::events::emit(db, principal, kind, &id, book, &data, now)?;
    }
    Ok(Note {
        id,
        book_id: book.to_owned(),
        href: input.href.clone(),
        start: input.start,
        end: input.end,
        quote: quote.to_owned(),
        body: body.to_owned(),
        chapter: input.chapter,
        created_at: now,
        updated_at: now,
        placement: None,
        revision: 1,
    })
}

const DRAFT_COLUMNS: &str =
    "id, book_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at";

fn draft(r: &Row<'_>) -> rusqlite::Result<Draft> {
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
}

/// Keeps a note a TV heard for the reader to finish elsewhere (`ReaderNoteStore.saveDraft`). Its ID is the note's to
/// be: sending it again keeps one draft, and a note saved already ends it. Another reader's ID is `invalid_note`.
pub fn save_draft(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
    input: &Input,
    device: Option<&str>,
    now: i64,
) -> Result<Draft> {
    let id = input.id.as_deref().ok_or(Error::Failure("invalid_note"))?;
    let owner_of = |table: &str| -> rusqlite::Result<Option<String>> {
        db.query_row(&format!("SELECT principal_id FROM {table} WHERE id=?"), [id], |r| {
            r.get(0)
        })
        .optional()
    };
    let note = owner_of("reader_note")?;
    if note.as_deref().is_some_and(|n| n != principal) {
        return Err(Error::Failure("invalid_note"));
    }
    let owner = owner_of("note_draft")?;
    if owner.as_deref().is_some_and(|o| o != principal) {
        return Err(Error::Failure("invalid_note"));
    }
    let (quote, body) = (kotlin::trim(&input.quote), kotlin::trim(&input.body));
    if note.is_none() && owner.is_none() {
        db.execute(
            "INSERT INTO note_draft(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            params![id, principal, book, edition, input.href, input.start, input.end, quote, body, input.chapter, device, now],
        )?;
    }
    let stored = db
        .query_row(
            &format!("SELECT {DRAFT_COLUMNS} FROM note_draft WHERE id=? AND principal_id=?"),
            [id, principal],
            draft,
        )
        .optional()?;
    Ok(stored.unwrap_or_else(|| Draft {
        id: id.to_owned(),
        book_id: book.to_owned(),
        href: input.href.clone(),
        start: input.start,
        end: input.end,
        quote: quote.to_owned(),
        body: body.to_owned(),
        chapter: input.chapter,
        from_device: device.map(str::to_owned),
        created_at: now,
    }))
}

/// `NoteSpot`: where a note could go in the book's new text, and that text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub text: String,
    pub chapter: Option<i32>,
}

/// `NoteReview`: a note whose passage the book's new file lost, with the closest spot found.
#[derive(Debug, Clone, Serialize)]
pub struct Review {
    pub note: Note,
    pub spot: Option<Spot>,
}

/// An edition's sections in spine order, as UTF-16 text (`NoteCarryOver.texts`).
fn texts(db: &Connection, edition: &str) -> rusqlite::Result<Vec<(String, Vec<u16>)>> {
    let rows = db
        .prepare("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // `buildMap { put(…) }`: a section listed twice keeps its first place and its last text.
    let mut out: Vec<(String, Vec<u16>)> = Vec::new();
    for (href, text) in rows {
        let units: Vec<u16> = text.encode_utf16().collect();
        match out.iter_mut().find(|(h, _)| *h == href) {
            Some(entry) => entry.1 = units,
            None => out.push((href, units)),
        }
    }
    Ok(out)
}

/// Every place `quote` starts in `text`, in order (`String.indexOf` repeated one unit on).
fn occurrences(text: &[u16], quote: &[u16]) -> Vec<usize> {
    if quote.is_empty() || quote.len() > text.len() {
        return Vec::new();
    }
    (0..=text.len() - quote.len())
        .filter(|&at| text[at..at + quote.len()] == *quote)
        .collect()
}

fn unit_is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace)
}

/// `NoteCarryOver.suggest`: the longest opening of the passage (at least 24 units, at most 160) found in the new
/// text, in its own section nearest the old place, else the one place in the book it occurs; spanning about as much
/// as the old passage did, ending on a whole word, never past its paragraph. The spot's chapter is the caller's.
fn suggest(texts: &[(String, Vec<u16>)], href: &str, start: i32, quote: &str) -> Option<Spot> {
    let q: Vec<u16> = kotlin::trim(quote).encode_utf16().collect();
    if q.len() < 24 {
        return None;
    }
    let mut size = q.len().min(160);
    while size >= 24 {
        let head = &q[..size];
        let near = texts.iter().find(|(h, _)| h == href).and_then(|(_, t)| {
            // `minByOrNull`: the first of the nearest.
            let mut best: Option<usize> = None;
            for at in occurrences(t, head) {
                let distance = |a: usize| (i64::try_from(a).unwrap_or(i64::MAX) - i64::from(start)).abs();
                if best.is_none_or(|b| distance(at) < distance(b)) {
                    best = Some(at);
                }
            }
            best.map(|at| (href.to_owned(), at))
        });
        let found = near.or_else(|| {
            let all: Vec<(String, usize)> = texts
                .iter()
                .flat_map(|(h, t)| occurrences(t, head).into_iter().map(|at| (h.clone(), at)))
                .collect();
            (all.len() == 1).then(|| all[0].clone())
        });
        if let Some((found_href, at)) = found {
            return Some(spot_at(texts, found_href, at, q.len(), size));
        }
        size = size * 2 / 3;
    }
    None
}

/// The spot `suggest` found at `at`, as long as a quote of `length` units, its opening `head` units long.
fn spot_at(texts: &[(String, Vec<u16>)], href: String, at: usize, length: usize, head: usize) -> Spot {
    let text = texts
        .iter()
        .find(|(h, _)| *h == href)
        .map_or(&[][..], |(_, t)| t.as_slice());
    let mut end = text.len().min(at + length);
    if let Some(newline) = text[at..].iter().position(|&u| u == u16::from(b'\n')).map(|p| p + at)
        && newline > at
        && newline < end
    {
        end = newline;
    }
    if end < text.len() && kotlin::unit_is_letter_or_digit(text[end]) {
        let space = text[..=end].iter().rposition(|&u| u == u16::from(b' '));
        if let Some(space) = space
            && space > at + head / 2
        {
            end = space;
        }
    }
    while end > at && unit_is_whitespace(text[end - 1]) {
        end -= 1;
    }
    Spot {
        href,
        start: i32::try_from(at).unwrap_or(i32::MAX),
        end: i32::try_from(end).unwrap_or(i32::MAX),
        text: kotlin::from_units(&text[at..end]),
        chapter: None,
    }
}

/// `NoteCarryOver.reviews`: the reader's notes on `book` waiting for review, each with the closest spot in
/// `edition` and that spot's chapter.
pub fn reviews(db: &Connection, principal: &str, book: &str, edition: &str) -> rusqlite::Result<Vec<Review>> {
    let waiting: Vec<Note> = for_book(db, principal, book)?
        .into_iter()
        .filter(|n| n.placement.as_deref() == Some("review"))
        .collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let texts = texts(db, edition)?;
    let mut out = Vec::with_capacity(waiting.len());
    for note in waiting {
        let spot = match suggest(&texts, &note.href, note.start, &note.quote) {
            Some(mut spot) => {
                spot.chapter = chapter(db, edition, &spot.href)?;
                Some(spot)
            }
            None => None,
        };
        out.push(Review { note, spot });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(sections: &[(&str, &str)]) -> Vec<(String, Vec<u16>)> {
        sections
            .iter()
            .map(|(h, t)| ((*h).to_owned(), t.encode_utf16().collect()))
            .collect()
    }

    #[test]
    fn a_changed_passage_is_found_by_its_opening_and_ends_on_a_word() {
        let book = texts(&[(
            "a.xhtml",
            "Intro.\nThe quick brown fox jumps over the lazy cat near the stream bank.\nNext",
        )]);
        let quote = "The quick brown fox jumps over the lazy dog near the river";
        let spot = suggest(&book, "a.xhtml", 7, quote).expect("a spot");
        assert_eq!((spot.start, spot.end), (7, 59));
        assert_eq!(spot.text, "The quick brown fox jumps over the lazy cat near the");
    }

    #[test]
    fn a_short_quote_or_an_opening_found_twice_elsewhere_has_no_spot() {
        let book = texts(&[
            ("a.xhtml", "Nothing like it here."),
            ("b.xhtml", "Mara left the old iron key by the door."),
            ("c.xhtml", "Mara left the old iron key by the door."),
        ]);
        assert!(suggest(&book, "a.xhtml", 0, "Mara left the key").is_none());
        assert!(suggest(&book, "a.xhtml", 0, "Mara left the old iron key by the door.").is_none());
        let once = suggest(&book[..2], "a.xhtml", 0, "Mara left the old iron key by the door.").expect("a spot");
        assert_eq!((once.href.as_str(), once.start, once.end), ("b.xhtml", 0, 39));
    }
}
