//! The word a reader's phone puts on their paired TV (Kotlin `display/DisplayReader.kt`): the phone attaches an
//! edition and a place to the TV, moves the place with numbered commands, each kept as a receipt so a retry is
//! answered as before, and the TV reads the word at the place.
//!
//! Everything lives in rows (`display_reader_session`, `display_command_receipt`): the phone's lease and the session's
//! end are times in them, checked on the next request. Neither server keeps any of it in memory.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_domain::reading::anchor::valid_offsets;

/// How long an attachment lasts after the phone last moved it.
const SESSION_SECONDS: i64 = 15 * 60;
/// How long the phone's lease on the TV lasts after its last command.
const LEASE_SECONDS: i64 = 30;
/// The last revision a command may name.
const MAX_REVISION: i32 = 1_000;
/// The longest run of text a word is looked for in, in UTF-16 units.
const WORD_WINDOW: usize = 512;

/// The attachment's epoch and the revision the TV shows now (`DisplayRevision`).
#[derive(Debug, Serialize)]
pub struct Revision {
    pub epoch: String,
    pub revision: i32,
}

/// What the TV shows (`DisplayReading`).
#[derive(Debug, Serialize)]
pub struct Reading {
    pub title: String,
    pub word: String,
    pub revision: i32,
}

/// The phone's place for the TV (`DisplayReadingInput`).
#[derive(Debug)]
pub struct Share<'a> {
    pub device: &'a str,
    pub href: &'a str,
    pub offset: i32,
}

/// A numbered move of the place (`DisplayCommand`).
#[derive(Debug)]
pub struct Command<'a> {
    pub device: &'a str,
    pub epoch: &'a str,
    pub revision: i32,
    pub operation: &'a str,
    pub href: &'a str,
    pub offset: i32,
}

/// A TV's attachment as it reads it (`DisplayAttachment`).
#[derive(Debug, Clone)]
pub struct Attachment {
    pub edition: String,
    pub href: String,
    pub offset: i32,
    pub title: String,
    /// The phone's session verifier.
    pub reader_session: Vec<u8>,
    pub revision: i32,
}

/// JDBC's `getInt`: the low 32 bits of the stored integer.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin reads the column as an Int")]
const fn int(value: i64) -> i32 {
    value as i32
}

/// `shareReading`: the phone attaches `edition` at its place to one of its reader's TVs, under a new `epoch`. 404
/// `display_not_found` for a TV not theirs or expired, 409 `shared_writer_busy` while the TV shares a reading, 422
/// `invalid_anchor` for a place the edition lacks.
#[expect(clippy::too_many_arguments, reason = "Kotlin's own arguments, with the new epoch")]
pub fn share(
    db: &Connection,
    reader: &str,
    edition: &str,
    title: &str,
    session: &[u8],
    place: &Share<'_>,
    epoch: &str,
    now: i64,
) -> Result<Revision> {
    let owned = db
        .query_row(
            "SELECT 1 FROM display_device WHERE id=? AND principal_id=? AND expires_at>?",
            params![place.device, reader, now],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !owned {
        return Err(Error::Failure("display_not_found"));
    }
    let shared = db
        .query_row(
            "SELECT 1 FROM shared_reading WHERE display_id=?",
            [place.device],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if shared {
        return Err(Error::Failure("shared_writer_busy"));
    }
    word(db, edition, place.href, place.offset)?;
    db.execute(
        "INSERT OR REPLACE INTO display_reader_session
         (device_id,edition_id,href,utf16_offset,title,owner_session,expires_at,epoch,lease_until) VALUES(?,?,?,?,?,?,?,?,?)",
        params![
            place.device,
            edition,
            place.href,
            place.offset,
            title,
            session,
            now + SESSION_SECONDS,
            epoch,
            now + LEASE_SECONDS
        ],
    )?;
    Ok(Revision {
        epoch: epoch.to_owned(),
        revision: 1,
    })
}

/// `applyDisplayCommand`: moves the place by one revision while the phone's lease holds. A command already applied is
/// answered as it was; 409 `display_command_expired` without a live lease, `display_command_conflict` for a reused
/// operation or a revision not the current one.
pub fn command(
    db: &Connection,
    reader: &str,
    edition: &str,
    session: &[u8],
    command: &Command<'_>,
    now: i64,
) -> Result<Revision> {
    let revision: i64 = db
        .query_row(
            "SELECT s.revision FROM display_reader_session s JOIN display_device d ON d.id=s.device_id
             WHERE s.device_id=? AND d.principal_id=? AND d.expires_at>? AND s.edition_id=?
                 AND s.owner_session=? AND s.epoch=? AND s.lease_until>?",
            params![command.device, reader, now, edition, session, command.epoch, now],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::Failure("display_command_expired"))?;
    let revision = int(revision);
    let receipt: Option<(String, i64, String, i64)> = db
        .query_row(
            "SELECT epoch,expected_revision,href,utf16_offset FROM display_command_receipt WHERE device_id=? AND operation_id=?",
            params![command.device, command.operation],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let answered = Revision {
        epoch: command.epoch.to_owned(),
        revision: command.revision.wrapping_add(1),
    };
    if let Some((epoch, expected, href, offset)) = receipt {
        if epoch != command.epoch
            || int(expected) != command.revision
            || href != command.href
            || int(offset) != command.offset
        {
            return Err(Error::Failure("display_command_conflict"));
        }
        return Ok(answered);
    }
    if revision != command.revision || revision >= MAX_REVISION {
        return Err(Error::Failure("display_command_conflict"));
    }
    word(db, edition, command.href, command.offset)?;
    db.execute(
        "UPDATE display_reader_session SET href=?,utf16_offset=?,revision=?,expires_at=?,lease_until=? WHERE device_id=?",
        params![
            command.href,
            command.offset,
            revision + 1,
            now + SESSION_SECONDS,
            now + LEASE_SECONDS,
            command.device
        ],
    )?;
    db.execute(
        "INSERT INTO display_command_receipt VALUES(?,?,?,?,?,?)",
        params![
            command.device,
            command.operation,
            command.epoch,
            command.revision,
            command.href,
            command.offset
        ],
    )?;
    Ok(Revision {
        epoch: command.epoch.to_owned(),
        revision: revision + 1,
    })
}

/// `displaySelf`: the TV the verifier of its cookie names, while it and its reader are live; else 401.
pub fn display_self(db: &Connection, verifier: &[u8], now: i64) -> Result<String> {
    db.query_row(
        "SELECT d.id FROM display_device d JOIN library_reader r ON r.id=d.principal_id
         JOIN library_active_source a ON a.connection_id=r.connection_id
         WHERE d.verifier=? AND d.expires_at>? AND r.active=1",
        params![verifier, now],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

/// `displayAttachment` after `displaySelf`: what TV `device` was given, while the attachment and the phone's session
/// last and the phone's reader still owns the TV.
pub fn attachment(db: &Connection, device: &str, now: i64) -> Result<Option<Attachment>> {
    Ok(db
        .query_row(
            "SELECT d.edition_id,d.href,d.utf16_offset,d.title,d.owner_session,d.revision FROM display_reader_session d
             JOIN reader_session s ON s.verifier=d.owner_session
             JOIN display_device device ON device.id=d.device_id AND device.principal_id=s.reader_id
             WHERE d.device_id=? AND d.expires_at>? AND s.expiry>?",
            params![device, now, now],
            |r| {
                Ok(Attachment {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    offset: int(r.get(2)?),
                    title: r.get(3)?,
                    reader_session: wordperch_accounts::reader::column_bytes(r.get_ref(4)?),
                    revision: int(r.get(5)?),
                })
            },
        )
        .optional()?)
}

/// `displayWord`: the word at a place, from its first character that isn't whitespace to the next whitespace, looked
/// for in the next 512 UTF-16 units; 422 `invalid_anchor` for a section the edition lacks or a place not in it.
pub fn word(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<String> {
    let text: String = db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, href],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::Failure("invalid_anchor"))?;
    word_in(&text.encode_utf16().collect::<Vec<u16>>(), offset).ok_or(Error::Failure("invalid_anchor"))
}

fn whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace)
}

fn word_in(text: &[u16], offset: i32) -> Option<String> {
    let start = usize::try_from(offset).ok()?;
    if !valid_offsets(text, offset, offset) || start >= text.len() {
        return None;
    }
    let end = text.len().min(start + WORD_WINDOW);
    let whole = i32::try_from(end).is_ok_and(|e| valid_offsets(text, offset, e));
    let limit = if whole { end } else { end - 1 };
    let run = &text[start..limit];
    let first = run.iter().position(|&u| !whitespace(u)).unwrap_or(run.len());
    let rest = &run[first..];
    let length = rest.iter().position(|&u| whitespace(u)).unwrap_or(rest.len());
    Some(kotlin::from_units(&rest[..length]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn the_word_starts_at_the_place_after_any_whitespace() {
        let text = units("The lantern  glowed.");
        assert_eq!(word_in(&text, 0).as_deref(), Some("The"));
        assert_eq!(word_in(&text, 3).as_deref(), Some("lantern"));
        assert_eq!(word_in(&text, 6).as_deref(), Some("ntern"));
        assert_eq!(word_in(&text, 11).as_deref(), Some("glowed."));
        assert_eq!(word_in(&units("a   "), 1).as_deref(), Some(""));
        assert_eq!(word_in(&text, 20), None);
        assert_eq!(word_in(&text, -1), None);
    }

    #[test]
    fn a_place_inside_a_surrogate_pair_is_no_place() {
        let text = units("x😀y");
        assert_eq!(word_in(&text, 2), None);
        assert_eq!(word_in(&text, 1).as_deref(), Some("😀y"));
    }

    #[test]
    fn the_window_never_ends_inside_a_surrogate_pair() {
        let mut text = "a".repeat(511);
        text.push('😀');
        let found = word_in(&units(&text), 0).unwrap();
        assert_eq!(found, "a".repeat(511));
    }
}
