mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::checkpoint::{self, Checkpoint, CheckpointRequest, Receipt, Save};
use wordperch_core::reading::kavita::{self, KavitaProgress, ProgressLocator};
pub use wordperch_reading_api::position::{RecoveryCode, RecoveryPreview, Saved, Stopped, TvSave};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

pub const RECOVERY_SECONDS: i64 = 30 * 24 * 3600;

pub fn checkpoint(db: &Connection, user: &str, edition: &str) -> Result<Option<Checkpoint>> {
    Ok(db
        .query_row_cached(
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

pub fn stopped(db: &Connection, since: i64, quiet_from: i64) -> Result<Vec<Stopped>> {
    Ok(db
        .prepare_cached(
            "SELECT c.principal_id, e.series_id, max(c.saved_at) FROM reading_checkpoint c
             JOIN reading_edition e ON e.id=c.edition_id
             WHERE c.saved_at>=?1 AND NOT EXISTS
                (SELECT 1 FROM reading_checkpoint n WHERE n.principal_id=c.principal_id AND n.saved_at>?2)
             GROUP BY c.principal_id, e.series_id ORDER BY max(c.saved_at), c.principal_id, e.series_id",
        )?
        .query_map([since, quiet_from], |r| {
            Ok(Stopped {
                reader: r.get(0)?,
                book: r.get(1)?,
                at: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn section_text(db: &Connection, edition: &str, href: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn section_hrefs(db: &Connection, edition: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT href FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn book_of(db: &Connection, edition: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT series_id FROM reading_edition WHERE id=?", [edition], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn read_editions(db: &Connection, user: &str, book: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT e.id FROM reading_edition e WHERE e.series_id=?1 AND (
                EXISTS (SELECT 1 FROM reading_checkpoint c WHERE c.edition_id=e.id AND c.principal_id=?2)
                OR EXISTS (SELECT 1 FROM confirmed_reading_range r WHERE r.edition_id=e.id AND r.principal_id=?2))
             ORDER BY e.id",
        )?
        .query_map([book, user], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn save(
    db: &Connection,
    user: &str,
    edition: &str,
    operation: &str,
    expected: i32,
    request: &CheckpointRequest,
) -> Result<Saved> {
    let receipt = db
        .query_row_cached(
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
                    utf16_offset=excluded.utf16_offset,revision=excluded.revision,saved_at=excluded.saved_at,saved_by=excluded.saved_by,
                    section_only=0",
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

pub fn save_tv(db: &Connection, user: &str, edition: &str, tv: TvSave<'_>) -> Result<(bool, Checkpoint)> {
    let TvSave {
        href,
        offset,
        expected_revision,
        saved_by,
    } = tv;
    let length: i32 = db
        .query_row_cached(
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
            saved_by = excluded.saved_by,
            section_only = 0",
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

pub fn opening<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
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
            let stored = kavita_progress::<L>(db, user, connection, &book).ok().flatten();
            kavita::kavita_place_from(&hrefs, stored.as_ref(), live, |href| section_text(db, edition, href))?
        }
    };
    Ok(checkpoint::opening_checkpoint(ours, theirs))
}

pub fn opening_place<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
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
            let stored = kavita_progress::<L>(db, user, connection, &book).ok().flatten();
            kavita::kavita_place_from(&hrefs, stored.as_ref(), live, |href| section_text(db, edition, href))?
        }
    };
    Ok(kavita::latest_place(ours, theirs))
}

pub fn kavita_progress<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    user: &str,
    connection: &str,
    book: &str,
) -> Result<Option<KavitaProgress>> {
    if !L::catalog_ready(db, user, connection)? {
        return Ok(None);
    }
    let mut found = None;
    let mut statement = db.prepare_cached(
        "SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p
            JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.connection_id=? AND p.pages_read > 0",
    )?;
    let mut rows = statement.query(params![user, connection])?;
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

struct Recovery {
    preview: RecoveryPreview,
    operation: String,
    accepted: bool,
}

fn recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<Recovery> {
    let found = db
        .query_row_cached(
            "SELECT original.generation,r.href,r.utf16_offset,r.operation_id,r.accepted_principal,r.accepted_edition
             FROM checkpoint_recovery r
             JOIN reading_edition prior ON prior.id=r.previous_edition
             JOIN library_copy prior_copy ON prior_copy.work_id=prior.series_id
             JOIN library_connection original ON original.id=prior_copy.connection_id
             JOIN library_reader reader ON reader.id=?1
             JOIN library_connection target ON target.id=reader.connection_id
             JOIN reading_edition current ON current.id=?2
             JOIN reading_resource previous_text ON previous_text.edition_id=prior.id AND previous_text.href=r.href
             JOIN reading_resource current_text ON current_text.edition_id=current.id AND current_text.href=r.href
             WHERE r.verifier=?3 AND r.expires_at>?4 AND original.generation<target.generation
                 AND prior.source_sha256=current.source_sha256 AND prior.text_version=current.text_version
                 AND previous_text.sha256=current_text.sha256
             ORDER BY original.generation LIMIT 1",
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

pub fn preview_recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<RecoveryPreview> {
    Ok(recovery(db, reader, edition, code, now)?.preview)
}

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
