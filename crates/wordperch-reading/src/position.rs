//! A reader's place in an edition (Kotlin `reading/Checkpoint.kt`, `reading/CheckpointRecovery.kt`, the TV's save in
//! `display/DisplayCinema.kt` and the opening place in `library/Library.kt`): reading it, saving it with its
//! receipt, a TV's save, and carrying it over a library's replacement with a recovery code. The decisions are
//! `wordperch_domain::reading::checkpoint`'s; this reads and writes the rows, statement for statement.
//!
//! `reading_checkpoint.saved_at` comes from SQLite's own clock, as Kotlin's statements take it.

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::{Error, Result};
use wordperch_domain::reading::checkpoint::{self, Checkpoint, CheckpointRequest, Receipt, Save};
use wordperch_domain::reading::kavita::{self, KavitaProgress, ProgressLocator};
use wordperch_library::catalog::sync;

/// How long a recovery code is good for.
pub const RECOVERY_SECONDS: i64 = 30 * 24 * 3600;

/// The reader's own place in `edition` (`checkpoint`).
pub fn checkpoint(db: &Connection, user: &str, edition: &str) -> Result<Option<Checkpoint>> {
    Ok(db
        .query_row(
            "SELECT href,utf16_offset,revision,saved_by,saved_at FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
            params![user, edition],
            |r| {
                Ok(Checkpoint {
                    href: r.get(0)?,
                    offset: r.get(1)?,
                    revision: r.get(2)?,
                    saved_by: r.get(3)?,
                    saved_at: r.get(4)?,
                })
            },
        )
        .optional()?)
}

/// A section's text, if the edition has it.
pub fn section_text(db: &Connection, edition: &str, href: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |r| r.get(0),
        )
        .optional()?)
}

/// The edition's sections, in reading order (`sectionHrefs`).
pub fn section_hrefs(db: &Connection, edition: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT href FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The book an edition was prepared from (`bookOfEdition`).
pub fn book_of(db: &Connection, edition: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT series_id FROM reading_edition WHERE id=?", [edition], |r| {
            r.get(0)
        })
        .optional()?)
}

/// What a save did (`CheckpointWrite`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// Saved now, or saved before by this operation.
    Saved(Checkpoint),
    /// Another device moved on: the current place, if any.
    Stale(Option<Checkpoint>),
    /// The operation was used for another save.
    Conflict,
}

/// `saveCheckpoint`: saves `request` as the reader's place once `expected` is still its revision, with a receipt for
/// `operation`, so the same save sent again answers the same.
pub fn save(
    db: &Connection,
    user: &str,
    edition: &str,
    operation: &str,
    expected: i32,
    request: &CheckpointRequest,
) -> Result<Saved> {
    let receipt = db
        .query_row(
            "SELECT edition_id,href,utf16_offset,expected_revision,revision FROM reading_checkpoint_receipt
             WHERE principal_id=? AND operation_id=?",
            params![user, operation],
            |r| {
                Ok(Receipt {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    offset: r.get(2)?,
                    expected_revision: r.get(3)?,
                    revision: r.get(4)?,
                })
            },
        )
        .optional()?;
    let current = if receipt.is_none() {
        checkpoint(db, user, edition)?
    } else {
        None
    };
    let fresh = receipt.is_none() && current.as_ref().map_or(0, |c| c.revision) == expected;
    let text = if fresh {
        section_text(db, edition, &request.href)?
    } else {
        None
    };
    let decided = checkpoint::decide_save(
        receipt.as_ref(),
        current.as_ref().map(|c| c.revision),
        text.as_deref(),
        edition,
        expected,
        request,
    )
    .map_err(|f| Error::Failure(f.0))?;
    Ok(match decided {
        Save::Replayed(saved) => Saved::Saved(saved),
        Save::Stale => Saved::Stale(current),
        Save::Conflict => Saved::Conflict,
        Save::Write(saved) => {
            db.execute(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
                 VALUES(?,?,?,?,?,CAST(strftime('%s','now') AS INTEGER),?)
                 ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href,
                    utf16_offset=excluded.utf16_offset,revision=excluded.revision,saved_at=excluded.saved_at,saved_by=excluded.saved_by",
                params![user, edition, saved.href, saved.offset, saved.revision, saved.saved_by],
            )?;
            db.execute(
                "INSERT INTO reading_checkpoint_receipt VALUES(?,?,?,?,?,?,?)",
                params![
                    user,
                    operation,
                    edition,
                    saved.href,
                    saved.offset,
                    expected,
                    saved.revision
                ],
            )?;
            crate::prepared::write_through(db, user, edition)?;
            Saved::Saved(saved)
        }
    })
}

/// `saveTvPlace`: a TV's place, clamped to its section's length in code points (SQLite's `LENGTH`). With
/// `expected_revision`, a place another device saved since is kept and answered unsaved. Refused `book_not_found` for
/// a section the edition hasn't.
pub fn save_tv(
    db: &Connection,
    user: &str,
    edition: &str,
    href: &str,
    offset: i32,
    expected_revision: Option<i32>,
    saved_by: Option<&str>,
) -> Result<(bool, Checkpoint)> {
    let length: i32 = db
        .query_row(
            "SELECT LENGTH(text) FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |r| Ok(r.get::<_, Option<i32>>(0)?.unwrap_or(0)),
        )
        .optional()?
        .ok_or(Error::Failure("book_not_found"))?;
    let current = checkpoint(db, user, edition)?;
    if let (Some(expected), Some(current)) = (expected_revision, &current)
        && current.revision != expected
    {
        return Ok((false, current.clone()));
    }
    let safe = offset.clamp(0, length.max(0));
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at, saved_by)
         VALUES(?, ?, ?, ?, 1, CAST(strftime('%s','now') AS INTEGER), ?)
         ON CONFLICT(principal_id, edition_id) DO UPDATE SET
            href = excluded.href,
            utf16_offset = excluded.utf16_offset,
            revision = reading_checkpoint.revision + 1,
            saved_at = excluded.saved_at,
            saved_by = excluded.saved_by",
        params![user, edition, href, safe, saved_by],
    )?;
    crate::prepared::write_through(db, user, edition)?;
    let saved = checkpoint(db, user, edition)?.unwrap_or(Checkpoint {
        href: href.to_owned(),
        offset: safe,
        revision: 1,
        saved_by: None,
        saved_at: None,
    });
    Ok((true, saved))
}

/// `readCheckpoint`'s answer: where a reader's device opens `edition`: their own place, or Kavita's when Kavita saved
/// later in another section. `live` is Kavita's own reader's place read just now, if any; the synced page comes from
/// the catalogue of `connection` once the reader's first sync finished.
pub fn opening(
    db: &Connection,
    user: &str,
    edition: &str,
    connection: &str,
    live: Option<&ProgressLocator>,
) -> Result<Option<Checkpoint>> {
    let ours = checkpoint(db, user, edition)?;
    let hrefs = section_hrefs(db, edition)?;
    let theirs = match book_of(db, edition)? {
        None => None,
        Some(book) => {
            // Kotlin reads the synced progress apart and takes any failure for none.
            let stored = kavita_progress(db, user, connection, &book).ok().flatten();
            kavita::kavita_place_from(&hrefs, stored.as_ref(), live, |href| section_text(db, edition, href))?
        }
    };
    Ok(checkpoint::opening_checkpoint(ours, theirs))
}

/// `openingPlace`: where a TV opens `edition`, the place saved most recently here or in Kavita's reader (with `live`,
/// Kavita's own reader's place read just now).
pub fn opening_place(
    db: &Connection,
    user: &str,
    edition: &str,
    connection: &str,
    live: Option<&ProgressLocator>,
) -> Result<Option<kavita::ReadPlace>> {
    let hrefs = section_hrefs(db, edition)?;
    let ours = checkpoint(db, user, edition)?.map(|c| kavita::our_place(&c.href, c.offset, c.saved_at.unwrap_or(0)));
    let theirs = match book_of(db, edition)? {
        None => None,
        Some(book) => {
            let stored = kavita_progress(db, user, connection, &book).ok().flatten();
            kavita::kavita_place_from(&hrefs, stored.as_ref(), live, |href| section_text(db, edition, href))?
        }
    };
    Ok(kavita::latest_place(ours, theirs))
}

/// Kavita's synced progress for `user` in `book` (`kavitaProgressFor`): none until their first sync finished.
pub fn kavita_progress(db: &Connection, user: &str, connection: &str, book: &str) -> Result<Option<KavitaProgress>> {
    if !sync::ready(db, user, connection)? {
        return Ok(None);
    }
    let mut found = None;
    let mut statement = db.prepare(
        "SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p
            JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.connection_id=? AND p.pages_read > 0",
    )?;
    let mut rows = statement.query(params![user, connection])?;
    // A map by book: the last row for the book wins.
    while let Some(r) = rows.next()? {
        if r.get::<_, String>(0)? == book {
            found = Some(KavitaProgress {
                pages_read: r.get(1)?,
                pages: r.get(2)?,
                last_read_at: r.get(3)?,
            });
        }
    }
    Ok(found)
}

/// A recovery code as the reader sees it (`CheckpointRecoveryCode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCode {
    pub code: String,
    pub expires_at: i64,
}

/// `exportCheckpointRecovery`: a code that carries the reader's place in `edition` to the same book in a library
/// that replaces this one. Ends expired codes, and this reader's unused ones for the edition. `code` is a fresh
/// [`wordperch_crypto::tokens::secret_token`] and `operation` a fresh UUID.
pub fn export_recovery(
    db: &Connection,
    reader: &str,
    edition: &str,
    code: &str,
    operation: &str,
    now: i64,
) -> Result<RecoveryCode> {
    let position = checkpoint(db, reader, edition)?.ok_or(Error::Failure("checkpoint_recovery_missing"))?;
    let expires = now + RECOVERY_SECONDS;
    db.execute("DELETE FROM checkpoint_recovery WHERE expires_at<=?", [now])?;
    db.execute(
        "DELETE FROM checkpoint_recovery WHERE previous_principal=? AND previous_edition=? AND accepted_principal IS NULL",
        params![reader, edition],
    )?;
    db.execute(
        "INSERT INTO checkpoint_recovery VALUES(?,?,?,?,?,?,?,NULL,NULL)",
        params![
            wordperch_crypto::tokens::verifier(code).as_slice(),
            reader,
            edition,
            position.href,
            position.offset,
            operation,
            expires
        ],
    )?;
    Ok(RecoveryCode {
        code: code.to_owned(),
        expires_at: expires,
    })
}

/// What a recovery code would restore (`CheckpointRecoveryPreview`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPreview {
    pub source_generation: i32,
    pub href: String,
    pub offset: i32,
}

struct Recovery {
    preview: RecoveryPreview,
    operation: String,
    accepted: bool,
}

fn recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<Recovery> {
    let found = db
        .query_row(
            "SELECT original.generation,r.href,r.utf16_offset,r.operation_id,r.accepted_principal,r.accepted_edition
             FROM checkpoint_recovery r
             JOIN library_reader oldreader ON oldreader.id=r.previous_principal
             JOIN library_connection original ON original.id=oldreader.connection_id
             JOIN library_reader newreader ON newreader.id=?1
             JOIN library_connection target ON target.id=newreader.connection_id
             JOIN reading_edition prior ON prior.id=r.previous_edition
             JOIN reading_edition current ON current.id=?2
             JOIN reading_resource previous_text ON previous_text.edition_id=prior.id AND previous_text.href=r.href
             JOIN reading_resource current_text ON current_text.edition_id=current.id AND current_text.href=r.href
             WHERE r.verifier=?3 AND r.expires_at>?4 AND original.generation<target.generation
                 AND prior.source_sha256=current.source_sha256 AND prior.text_version=current.text_version
                 AND previous_text.sha256=current_text.sha256",
            params![
                reader,
                edition,
                wordperch_crypto::tokens::verifier(code).as_slice(),
                now
            ],
            |r| {
                Ok((
                    RecoveryPreview {
                        source_generation: r.get::<_, Option<i32>>(0)?.unwrap_or(0),
                        href: r.get(1)?,
                        offset: r.get(2)?,
                    },
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .optional()?;
    let (preview, operation, accepted, accepted_edition) =
        found.ok_or(Error::Failure("checkpoint_recovery_invalid"))?;
    if let Some(by) = &accepted
        && (by != reader || accepted_edition.as_deref() != Some(edition))
    {
        return Err(Error::Failure("checkpoint_recovery_invalid"));
    }
    let accepted = accepted.is_some();
    if !accepted && checkpoint(db, reader, edition)?.is_some() {
        return Err(Error::Failure("checkpoint_recovery_conflict"));
    }
    Ok(Recovery {
        preview,
        operation,
        accepted,
    })
}

/// `previewCheckpointRecovery`: where a code would put the reader in `edition`.
pub fn preview_recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<RecoveryPreview> {
    Ok(recovery(db, reader, edition, code, now)?.preview)
}

/// `restoreCheckpointRecovery`: saves the code's place as the reader's first in `edition`, through the code's own
/// receipt, so restoring again answers the same. The first restore marks the code used and audits it.
pub fn restore_recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<Checkpoint> {
    let position = recovery(db, reader, edition, code, now)?;
    let request = CheckpointRequest {
        href: position.preview.href.clone(),
        offset: position.preview.offset,
        device: None,
    };
    let Saved::Saved(saved) = save(db, reader, edition, &position.operation, 0, &request)? else {
        return Err(Error::Failure("checkpoint_recovery_conflict"));
    };
    if !position.accepted {
        db.execute(
            "UPDATE checkpoint_recovery SET accepted_principal=?,accepted_edition=? WHERE verifier=?",
            params![reader, edition, wordperch_crypto::tokens::verifier(code).as_slice()],
        )?;
        db.execute(
            "INSERT INTO installation_audit(action,occurred_at) VALUES('archived-checkpoint-restored',?)",
            [now],
        )?;
    }
    Ok(saved)
}
