//! Shared reading between a reader's phone or browser and their paired TV (Kotlin `reading/SharedReading.kt` and the
//! shared-reading parts of `library/Library.kt`): starting a session on a TV, reading it from either side, its text,
//! numbered commands with their receipts, and stopping it. The decisions are `wordperch_domain::reading::shared`'s;
//! this reads and writes the rows, statement for statement.
//!
//! Everything lives in rows (`shared_reading`, `shared_reading_receipt`). A lease is live only under the boot it was
//! written in, and both servers use the front door's boot ID, so either may answer any of these routes; a session
//! from another boot, or one left playing past its lease, is reset by the next read.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};
use wordperch_domain::reading::checkpoint::CheckpointRequest;
use wordperch_domain::reading::shared::{self as rules, Command, Outcome, Receipt, Session, SharedBook, Update};

use crate::{display, evidence, position};

/// A reader's session on a TV, as a request finds it (`SharedAccess`): the TV, the edition and the web session that
/// owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub device: String,
    pub edition: String,
    pub web_session: Vec<u8>,
}

/// A session as either side sees it (`SharedSnapshot`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub device_id: String,
    pub session_id: String,
    pub title: String,
    pub href: String,
    pub offset: i32,
    pub wpm: i32,
    pub playing: bool,
    pub started_at: i64,
    pub writer: String,
    pub epoch: String,
    pub revision: i32,
    pub pending: Option<String>,
    pub lease_until: i64,
    pub server_time: i64,
    pub has_next: bool,
}

/// A command's answer (`SharedReply`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub accepted_revision: i32,
    pub snapshot: Snapshot,
}

/// The session's current section (`SharedText`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub session_id: String,
    pub href: String,
    pub text: String,
    pub sha256: String,
}

/// A session to start (`SharedStart`).
#[derive(Debug, Clone)]
pub struct Start<'a> {
    pub device: &'a str,
    pub href: &'a str,
    pub offset: i32,
    pub wpm: i32,
}

/// JDBC's `getInt`: the low 32 bits of the stored integer.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin reads the column as an Int")]
const fn int(value: i64) -> i32 {
    value as i32
}

/// `webSharedAccess`: the session the browser's `web` session owns on `edition`, while its TV is paired.
pub fn web_access(db: &Connection, edition: &str, web: &[u8], now_ms: i64) -> Result<Option<Access>> {
    Ok(db
        .query_row(
            "SELECT r.display_id FROM shared_reading r JOIN display_device d ON d.id=r.display_id
             WHERE r.edition_id=? AND r.owner_session=? AND d.expires_at>?",
            params![edition, web, now_ms / 1000],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(|device| Access {
            device,
            edition: edition.to_owned(),
            web_session: web.to_vec(),
        }))
}

/// `displaySharedAccess`: the TV its cookie's `verifier` names (401 when it isn't paired), then its session, while
/// the phone's session that owns it lasts.
pub fn tv_access(db: &Connection, verifier: &[u8], now_ms: i64) -> Result<Option<Access>> {
    let device = display::display_self(db, verifier, now_ms / 1000)?;
    Ok(db
        .query_row(
            "SELECT r.display_id,r.edition_id,r.owner_session
             FROM shared_reading r JOIN reader_session s ON s.verifier=r.owner_session
             JOIN display_device d ON d.id=r.display_id AND d.principal_id=s.reader_id
             WHERE r.display_id=? AND s.expiry>?",
            params![device, now_ms / 1000],
            |r| {
                Ok(Access {
                    device: r.get(0)?,
                    edition: r.get(1)?,
                    web_session: wordperch_accounts::reader::column_bytes(r.get_ref(2)?),
                })
            },
        )
        .optional()?)
}

/// `sharedRow`: the TV's session as stored.
pub fn row(db: &Connection, device: &str) -> Result<Option<Session>> {
    Ok(db
        .query_row(
            "SELECT edition_id,title,href,offset,wpm,playing,started_ms,writer,epoch,revision,pending,pending_ms,lease_ms,boot,
                checkpoint_revision,resume_offset,session_id,evidence_offset,evidence_ms
             FROM shared_reading WHERE display_id=?",
            [device],
            |r| {
                Ok(Session {
                    device: device.to_owned(),
                    edition: r.get(0)?,
                    title: r.get(1)?,
                    href: r.get(2)?,
                    offset: int(r.get(3)?),
                    wpm: int(r.get(4)?),
                    playing: r.get::<_, i64>(5)? != 0,
                    started_at: r.get(6)?,
                    writer: r.get(7)?,
                    epoch: r.get(8)?,
                    revision: int(r.get(9)?),
                    pending: r.get(10)?,
                    pending_until: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                    lease_until: r.get(12)?,
                    boot: r.get(13)?,
                    checkpoint_revision: int(r.get(14)?),
                    resume_offset: int(r.get(15)?),
                    session_id: r.get(16)?,
                    evidence_offset: r.get::<_, Option<i64>>(17)?.map(int),
                    evidence_at: r.get(18)?,
                })
            },
        )
        .optional()?)
}

/// `nextResource`: the section after `href` in reading order whose blocks hold text.
fn next_section(db: &Connection, edition: &str, href: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT href FROM reading_block WHERE edition_id=?1 AND end_utf16>0
                AND spine_index>(SELECT MIN(spine_index) FROM reading_block WHERE edition_id=?1 AND href=?2)
             ORDER BY spine_index LIMIT 1",
            params![edition, href],
            |r| r.get(0),
        )
        .optional()?)
}

/// The session as a client is told it at `now_ms`.
fn view(db: &Connection, session: Session, now_ms: i64) -> Result<Snapshot> {
    let has_next = next_section(db, &session.edition, &session.href)?.is_some();
    let pending = session.pending_at(now_ms).map(str::to_owned);
    Ok(Snapshot {
        device_id: session.device,
        session_id: session.session_id,
        title: session.title,
        href: session.href,
        offset: session.offset,
        wpm: session.wpm,
        playing: session.playing,
        started_at: session.started_at,
        writer: session.writer,
        epoch: session.epoch,
        revision: session.revision,
        pending,
        lease_until: session.lease_until,
        server_time: now_ms,
        has_next,
    })
}

/// `sharedSnapshot`'s row: the TV's session at `now_ms`, reset first when it was written under another boot or plays
/// with its lease run out. 404 `shared_session_missing` when there is none.
fn current(db: &Connection, access: &Access, now_ms: i64, boot: &str) -> Result<Session> {
    let session = row(db, &access.device)?.ok_or(Error::Failure("shared_session_missing"))?;
    if !session.stale(boot, now_ms) {
        return Ok(session);
    }
    db.execute(
        "UPDATE shared_reading SET playing=0,pending=NULL,pending_ms=NULL,offset=resume_offset,started_ms=?,boot=?,
            epoch=?,revision=revision+1,lease_ms=0,evidence_offset=NULL,evidence_ms=NULL WHERE display_id=?",
        params![now_ms, boot, wordperch_accounts::uuid()?, access.device],
    )?;
    row(db, &access.device)?.ok_or(Error::Internal("Required value was null."))
}

/// `sharedSnapshot`: the session as a client is told it, reset first when it must be.
pub fn snapshot(db: &Connection, access: &Access, now_ms: i64, boot: &str) -> Result<Snapshot> {
    let session = current(db, access, now_ms, boot)?;
    view(db, session, now_ms)
}

/// `resource`: a section's text and digest, refused `invalid_anchor` when the edition hasn't it.
fn resource(db: &Connection, edition: &str, href: &str) -> Result<(String, String)> {
    db.query_row(
        "SELECT text,sha256 FROM reading_resource WHERE edition_id=? AND href=?",
        params![edition, href],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or(Error::Failure("invalid_anchor"))
}

/// `startShared`: the browser's `web` session starts reading `edition` (titled `title`) on one of the reader's TVs,
/// replacing any session the browser or the TV had and the word on the TV. Refused `display_not_found` for a TV not
/// theirs, `invalid_anchor` for a place not in the section, `shared_writer_busy` while the TV or the browser has a
/// session playing or written by the TV under a live lease.
#[expect(clippy::too_many_arguments, reason = "Kotlin's own arguments, with the boot")]
pub fn start(
    db: &Connection,
    edition: &str,
    user: &str,
    web: &[u8],
    title: &str,
    request: &Start<'_>,
    now_ms: i64,
    boot: &str,
) -> Result<Snapshot> {
    let mine = db
        .query_row(
            "SELECT 1 FROM display_device WHERE principal_id=? AND expires_at>? AND id=?",
            params![user, now_ms / 1000, request.device],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !mine {
        return Err(Error::Failure("display_not_found"));
    }
    let (text, _) = resource(db, edition, request.href)?;
    rules::require_point(&text, request.offset)?;
    let in_use = db
        .query_row(
            "SELECT 1 FROM shared_reading WHERE (display_id=? OR owner_session=?) AND boot=? AND lease_ms>?
                AND (playing=1 OR writer='tv')",
            params![request.device, web, boot, now_ms],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if in_use {
        return Err(Error::Failure("shared_writer_busy"));
    }
    db.execute(
        "DELETE FROM shared_reading WHERE owner_session=? OR display_id=?",
        params![web, request.device],
    )?;
    db.execute("DELETE FROM display_reader_session WHERE device_id=?", [request.device])?;
    let revision = position::checkpoint(db, user, edition)?.map_or(0, |c| c.revision);
    db.execute(
        "INSERT INTO shared_reading(display_id,edition_id,owner_session,title,href,offset,wpm,playing,started_ms,
            writer,epoch,revision,lease_ms,boot,pending,pending_ms,checkpoint_revision,resume_offset,session_id)
         VALUES(?,?,?,?,?,?,?,0,?,'web',?,1,?,?,NULL,NULL,?,?,?)",
        params![
            request.device,
            edition,
            web,
            title,
            request.href,
            request.offset,
            request.wpm,
            now_ms,
            wordperch_accounts::uuid()?,
            now_ms + rules::LEASE_MILLIS,
            boot,
            revision,
            request.offset,
            wordperch_accounts::uuid()?
        ],
    )?;
    let access = Access {
        device: request.device.to_owned(),
        edition: edition.to_owned(),
        web_session: web.to_vec(),
    };
    snapshot(db, &access, now_ms, boot)
}

/// `stopSharedPlayback`'s work: the browser's `web` session ends its session on `edition`, unless the TV writes it
/// and plays (`shared_writer_busy`). Nothing to end is not a failure.
pub fn stop(db: &Connection, edition: &str, web: &[u8], now_ms: i64, boot: &str) -> Result<()> {
    if let Some(access) = web_access(db, edition, web, now_ms)? {
        let session = current(db, &access, now_ms, boot)?;
        if session.writer == "tv" && session.playing {
            return Err(Error::Failure("shared_writer_busy"));
        }
    }
    db.execute(
        "DELETE FROM shared_reading WHERE owner_session=? AND edition_id=?",
        params![web, edition],
    )?;
    Ok(())
}

/// `loadSharedText`: the text of the session's current section `href`; 404 `shared_session_missing` for another.
pub fn text(db: &Connection, access: &Access, href: &str) -> Result<Text> {
    let session = row(db, &access.device)?.ok_or(Error::Failure("shared_session_missing"))?;
    if session.href != href {
        return Err(Error::Failure("shared_session_missing"));
    }
    let (text, sha256) = resource(db, &access.edition, href)?;
    Ok(Text {
        session_id: session.session_id,
        href: href.to_owned(),
        text,
        sha256,
    })
}

/// What a command reads, from the rows, in Kotlin's order.
struct Rows<'a> {
    db: &'a Connection,
    user: &'a str,
    edition: &'a str,
    operation: &'a str,
    boot: &'a str,
    now_ms: i64,
}

impl SharedBook for Rows<'_> {
    type Error = Error;

    fn writer_busy(&mut self) -> Result<bool> {
        Ok(
            evidence::shared_writer_active(self.db, self.user, self.boot, self.now_ms)?
                || evidence::solo_writer_active(self.db, self.user, self.boot, self.now_ms)?,
        )
    }

    fn next_section(&mut self, href: &str) -> Result<Option<String>> {
        next_section(self.db, self.edition, href)
    }

    fn text(&mut self, href: &str) -> Result<Option<String>> {
        position::section_text(self.db, self.edition, href)
    }

    fn save_place(&mut self, href: &str, offset: i32, base: i32) -> Result<Option<i32>> {
        let request = CheckpointRequest {
            href: href.to_owned(),
            offset,
            device: None,
        };
        Ok(
            match position::save(self.db, self.user, self.edition, self.operation, base, &request)? {
                position::Saved::Saved(place) => Some(place.revision),
                position::Saved::Stale(_) | position::Saved::Conflict => None,
            },
        )
    }

    fn place_revision(&mut self) -> Result<i32> {
        Ok(position::checkpoint(self.db, self.user, self.edition)?.map_or(0, |c| c.revision))
    }
}

/// `changeShared`: `command` from `actor` (`web` or `tv`) on the session `access` names, for the reader `user`.
pub fn command(
    db: &Connection,
    user: &str,
    access: &Access,
    actor: &str,
    command: &Command,
    now_ms: i64,
    boot: &str,
) -> Result<Reply> {
    let state = current(db, access, now_ms, boot)?;
    let receipt = db
        .query_row(
            "SELECT actor,request,revision FROM shared_reading_receipt WHERE display_id=? AND operation=?",
            params![access.device, command.operation_id],
            |r| {
                Ok(Receipt {
                    actor: r.get(0)?,
                    request: r.get(1)?,
                    revision: int(r.get(2)?),
                })
            },
        )
        .optional()?;
    let mut rows = Rows {
        db,
        user,
        edition: &access.edition,
        operation: &command.operation_id,
        boot,
        now_ms,
    };
    let (update, read) = match rules::change(&state, receipt.as_ref(), actor, command, now_ms, &mut rows)? {
        Outcome::Replayed(revision) => {
            return Ok(Reply {
                accepted_revision: revision,
                snapshot: view(db, state, now_ms)?,
            });
        }
        Outcome::Changed { update, read } => (update, read),
    };
    if let Some(read) = read {
        evidence::save_range(db, user, &access.edition, &read.href, &read.text, read.range)?;
        evidence::record_time(db, user, &access.edition, &read.text, read.range, read.elapsed, now_ms)?;
    }
    let epoch = if update.new_epoch {
        wordperch_accounts::uuid()?
    } else {
        state.epoch
    };
    write(db, &access.device, &update, &epoch)?;
    db.execute(
        "INSERT INTO shared_reading_receipt VALUES(?,?,?,?,?)",
        params![
            access.device,
            command.operation_id,
            actor,
            command.payload(),
            update.revision
        ],
    )?;
    db.execute(
        "DELETE FROM shared_reading_receipt WHERE display_id=? AND revision<=?",
        params![access.device, update.revision.wrapping_sub(rules::RECEIPTS_KEPT)],
    )?;
    let after = row(db, &access.device)?.ok_or(Error::Internal("Required value was null."))?;
    Ok(Reply {
        accepted_revision: update.revision,
        snapshot: view(db, after, now_ms)?,
    })
}

/// The session's row after a command.
fn write(db: &Connection, device: &str, update: &Update, epoch: &str) -> Result<()> {
    db.execute(
        "UPDATE shared_reading SET href=?,offset=?,wpm=?,playing=?,started_ms=?,writer=?,epoch=?,revision=?,lease_ms=?,
            pending=?,pending_ms=?,checkpoint_revision=?,resume_offset=?,evidence_offset=?,evidence_ms=? WHERE display_id=?",
        params![
            update.href,
            update.offset,
            update.wpm,
            update.playing,
            update.started_at,
            update.writer,
            epoch,
            update.revision,
            update.lease_until,
            update.pending,
            update.pending_until,
            update.checkpoint_revision,
            update.resume_offset,
            update.evidence_offset,
            update.evidence_at,
            device
        ],
    )?;
    Ok(())
}
