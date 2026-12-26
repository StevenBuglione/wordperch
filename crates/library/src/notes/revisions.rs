use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Deserialize;
use wordperch_core::utf16;
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use super::{Note, Revision, Revisions, one};

#[derive(Debug, Clone, Copy)]
pub struct Kept<'a> {
    pub principal: &'a str,
    pub edition: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Revised<'a> {
    pub reason: &'a str,
    pub absorbed: Option<&'a str>,
    pub at: i64,
}

fn snapshot(db: &Connection, kept: Kept<'_>, note: &Note, revised: Revised<'_>) -> rusqlite::Result<()> {
    let Kept { principal, edition } = kept;
    let Revised { reason, absorbed, at } = revised;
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

pub fn commit(db: &Connection, kept: Kept<'_>, before: &Note, after: &Note, revised: Revised<'_>) -> Result<Note> {
    let (principal, now) = (kept.principal, revised.at);
    let first = Revised {
        reason: if before.revision == 1 { "created" } else { "edit" },
        absorbed: None,
        at: before.updated_at,
    };
    snapshot(db, kept, before, first)?;
    let next = Note {
        revision: before.revision + 1,
        updated_at: now,
        ..after.clone()
    };
    let changed = db.execute(
        "UPDATE reader_note SET href=?, start_offset=?, end_offset=?, quote=?, body=?, revision=?, updated_at=?
         WHERE id=? AND principal_id=? AND revision=?",
        params![
            next.href,
            next.start,
            next.end,
            next.quote,
            next.body,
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
    let passage = |n: &Note| (n.href.clone(), n.start, n.end, n.quote.clone());
    if passage(before) != passage(&next) {
        db.execute("DELETE FROM reader_note_place WHERE note_id=?", [&before.id])?;
    }
    snapshot(db, kept, &next, revised)?;
    Ok(next)
}

const fn plain(reason: &str, at: i64) -> Revised<'_> {
    Revised {
        reason,
        absorbed: None,
        at,
    }
}

pub fn change(db: &Connection, principal: &str, id: &str, body: &str, now: i64, expected: Option<i32>) -> Result<Note> {
    if utf16::utf16_len(body) > 8000 || body.contains('\0') {
        return Err(Error::Failure("invalid_note"));
    }
    let (note, edition) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    let body = utf16::trim(body);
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
    let kept = Kept {
        principal,
        edition: &edition,
    };
    commit(db, kept, &note, &after, plain("edit", now))
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Absorbed {
    pub note: Note,
    pub edition: String,
}

impl Absorbed {
    pub(crate) fn stored(note: &Note, edition: &str) -> String {
        serde_json::json!({ "note": note.stored(), "edition": edition }).to_string()
    }
}

pub fn revisions(db: &Connection, principal: &str, id: &str) -> Result<Revisions> {
    let (note, _) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    let kept = db
        .prepare_cached("SELECT revision, body, quote, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note_revision.edition_id AND c.href=reader_note_revision.href
                AND c.utf16_offset<=reader_note_revision.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), reason, created_at, absorbed FROM reader_note_revision
             WHERE note_id=? AND principal_id=? ORDER BY revision DESC LIMIT 200")?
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
                        if utf16::is_blank(&a.note.body) {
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

pub fn restore(db: &Connection, principal: &str, id: &str, revision: i32, expected: i32, now: i64) -> Result<Note> {
    let (note, edition) = one(db, principal, id)?.ok_or(Error::Failure("note_not_found"))?;
    if expected != note.revision {
        return Err(Error::Failure("note_changed"));
    }
    if revision == note.revision {
        return Ok(note);
    }
    let target = db
        .query_row_cached(
            "SELECT edition_id, href, start_offset, end_offset, quote, body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note_revision.edition_id AND c.href=reader_note_revision.href
                AND c.utf16_offset<=reader_note_revision.start_offset ORDER BY c.utf16_offset DESC LIMIT 1) FROM reader_note_revision WHERE note_id=? AND principal_id=? AND revision=?",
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
        .prepare_cached(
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
    let kept = Kept {
        principal,
        edition: &edition,
    };
    commit(db, kept, &note, &after, plain("restore", now))
}

fn unabsorb(db: &Connection, principal: &str, a: &Absorbed) -> Result<()> {
    if one(db, principal, &a.note.id)?.is_some() {
        return Ok(());
    }
    let n = &a.note;
    db.execute(
        "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, revision, author)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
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
            n.revision,
            n.author
        ],
    )?;
    db.execute(
        "DELETE FROM reader_note_absorbed WHERE id=? AND principal_id=?",
        [&n.id, principal],
    )?;
    Ok(())
}
