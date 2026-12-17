//! Shared reading between a reader's phone or browser and their paired TV (`reading/SharedReading.kt`): one session per
//! TV, which one side writes at a time under a 30-second lease. Each numbered command moves the session on by one
//! revision and is kept as a receipt, so a retry is answered as before. Pausing, offering the other side the session,
//! finishing a section and turning to the next save the reader's place; a stretch watched long enough while playing
//! counts as read.
//!
//! The decisions are here; the caller reads and writes the rows, and does the reads a decision needs, in Kotlin's
//! order, through [`SharedBook`]. Pinned by `tests/fixtures/reading-rules/shared.json`.

use std::fmt::Write as _;

use super::anchor::valid_offsets;
use super::coverage::ReadRange;
use super::evidence::reading_dwell;
use super::{Failure, length, units};

/// How long a session's writer holds it after each command, in milliseconds.
pub const LEASE_MILLIS: i64 = 30_000;
/// How many revisions of receipts a session keeps.
pub const RECEIPTS_KEPT: i32 = 1_024;
/// The time one 32-unit run of text takes at the least, while a shared session plays.
const MILLIS_PER_32_UNITS: i32 = 25;

/// Commands that carry the reader's place.
const POSITIONED: [&str; 6] = ["heartbeat", "pause", "offer", "finish", "speed", "cancel_offer"];
/// Commands without one.
const UNPOSITIONED: [&str; 4] = ["play", "accept", "reclaim", "next"];
/// Commands that save the reader's place.
const BOOKMARKS: [&str; 4] = ["pause", "offer", "finish", "next"];
/// Commands whose observed end may count as read.
const OBSERVING: [&str; 5] = ["heartbeat", "pause", "offer", "speed", "finish"];

const INVALID: Failure = Failure("invalid_anchor");
const CONFLICT: Failure = Failure("shared_writer_conflict");

/// A shared session's row (`shared_reading`), as `sharedRow` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub device: String,
    pub edition: String,
    pub session_id: String,
    pub title: String,
    pub href: String,
    pub offset: i32,
    pub wpm: i32,
    pub playing: bool,
    pub started_at: i64,
    /// `web` or `tv`.
    pub writer: String,
    pub epoch: String,
    pub revision: i32,
    /// The side offered the session, as stored: see [`Session::pending_at`].
    pub pending: Option<String>,
    /// When the offer lapses; 0 when there is none (JDBC's `getLong` of a NULL).
    pub pending_until: i64,
    pub lease_until: i64,
    pub boot: String,
    pub checkpoint_revision: i32,
    pub resume_offset: i32,
    pub evidence_offset: Option<i32>,
    pub evidence_at: Option<i64>,
}

impl Session {
    /// The side offered the session at `now`, while the offer lasts.
    pub fn pending_at(&self, now: i64) -> Option<&str> {
        self.pending.as_deref().filter(|_| self.pending_until > now)
    }

    /// `sharedSnapshot`: whether any read at `now` resets the session, because it was written under another boot, or
    /// it plays with its lease run out. A reset stops it at its resume offset under a new epoch and the next revision.
    pub fn stale(&self, boot: &str, now: i64) -> bool {
        !(self.boot == boot && (self.lease_until > now || !self.playing))
    }
}

/// One command (`SharedCommand`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub epoch: String,
    pub revision: i32,
    pub operation_id: String,
    pub action: String,
    pub offset: Option<i32>,
    pub wpm: Option<i32>,
    pub observed_end: Option<i32>,
}

impl Command {
    /// The route's check before anything is read (`invalid_shared_command`): UUIDs, a revision from 1, a known action,
    /// an offset and an observed end only with a positioned one (never an observed end to cancel an offer, and only
    /// past 0), and a speed of 60 to 2400 words a minute exactly when the action is `speed`.
    pub fn valid(&self) -> bool {
        let positioned = POSITIONED.contains(&self.action.as_str());
        let observed_ok = self
            .observed_end
            .is_none_or(|end| positioned && self.action != "cancel_offer" && end > 0);
        is_uuid(&self.epoch)
            && is_uuid(&self.operation_id)
            && self.revision >= 1
            && (positioned || UNPOSITIONED.contains(&self.action.as_str()))
            && (self.offset.is_none() || positioned)
            && observed_ok
            && (self.action == "speed") == self.wpm.is_some()
            && self.wpm.is_none_or(|wpm| (60..=2400).contains(&wpm))
    }

    /// The command as its receipt keeps it: Kotlin's plain `Json.encodeToString`, fields in declaration order and the
    /// optional ones left out when they are null.
    pub fn payload(&self) -> String {
        let mut out = format!(
            "{{\"epoch\":{},\"revision\":{},\"operationId\":{},\"action\":{}",
            quoted(&self.epoch),
            self.revision,
            quoted(&self.operation_id),
            quoted(&self.action)
        );
        for (name, value) in [
            ("offset", self.offset),
            ("wpm", self.wpm),
            ("observedEnd", self.observed_end),
        ] {
            if let Some(value) = value {
                let _ = write!(out, ",\"{name}\":{value}");
            }
        }
        out.push('}');
        out
    }
}

/// Kotlin's `uuidFormat`: lower-case hexadecimal in the 8-4-4-4-12 groups.
pub fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

/// A JSON string as kotlinx.serialization writes it.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `requirePoint`: a place a shared session may stand at in a section's `text`: before its end, between characters.
pub fn require_point(text: &str, offset: i32) -> Result<(), Failure> {
    let units = units(text);
    if offset >= length(&units) || !valid_offsets(&units, offset, offset) {
        return Err(INVALID);
    }
    Ok(())
}

/// A command applied before (`shared_reading_receipt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub actor: String,
    pub request: String,
    pub revision: i32,
}

/// What a command decision reads, asked only when Kotlin asks and in its order.
pub trait SharedBook {
    type Error: From<Failure>;
    /// `sharedWriterActive || soloWriterActive`: another shared session of the reader plays, or their evidence writer
    /// holds a live lease, under this boot.
    fn writer_busy(&mut self) -> Result<bool, Self::Error>;
    /// `nextResource`: the section after `href` in reading order that has text.
    fn next_section(&mut self, href: &str) -> Result<Option<String>, Self::Error>;
    /// A section's text, `None` when the edition hasn't it.
    fn text(&mut self, href: &str) -> Result<Option<String>, Self::Error>;
    /// `saveCheckpoint` under the command's operation, expecting `base`: the place's revision once saved (or saved
    /// before by the same operation), `None` when the place moved on or the operation was used for another save.
    fn save_place(&mut self, href: &str, offset: i32, base: i32) -> Result<Option<i32>, Self::Error>;
    /// The revision of the reader's place now, 0 for none.
    fn place_revision(&mut self) -> Result<i32, Self::Error>;
}

/// What a command does to the session's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub href: String,
    pub offset: i32,
    pub wpm: i32,
    pub playing: bool,
    pub started_at: i64,
    pub writer: String,
    /// Whether the writer changed hands, which takes a new epoch.
    pub new_epoch: bool,
    pub revision: i32,
    pub lease_until: i64,
    pub pending: Option<String>,
    pub pending_until: Option<i64>,
    pub checkpoint_revision: i32,
    pub resume_offset: i32,
    pub evidence_offset: Option<i32>,
    pub evidence_at: Option<i64>,
}

/// A stretch the reader watched long enough to count as read: saved as a confirmed range of `href` (merged with what
/// touches it) and added to their reading time for `elapsed` milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub href: String,
    pub text: String,
    pub range: ReadRange,
    pub elapsed: i64,
}

/// What a command does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The same command was applied before, at this revision: answer it with the session as it is, write nothing.
    Replayed(i32),
    /// Write the row and the receipt at `update.revision`, after `read` if any.
    Changed { update: Box<Update>, read: Option<Read> },
}

/// `changeShared`'s decision for `command` from `actor` (`web` or `tv`) on `state`, the session as read at `now` (after
/// any reset). `receipt` is the command's operation's receipt, if any.
pub fn change<B: SharedBook>(
    state: &Session,
    receipt: Option<&Receipt>,
    actor: &str,
    command: &Command,
    now: i64,
    book: &mut B,
) -> Result<Outcome, B::Error> {
    if let Some(receipt) = receipt {
        if receipt.actor != actor || receipt.request != command.payload() {
            return Err(CONFLICT.into());
        }
        return Ok(Outcome::Replayed(receipt.revision));
    }
    let handover = admit(state, actor, command, now)?;
    let action = command.action.as_str();
    if action == "play" && (state.playing || book.writer_busy()?) {
        return Err(Failure("reading_writer_busy").into());
    }
    let next_href = if action == "next" {
        book.next_section(&state.href)?.ok_or(INVALID)?
    } else {
        state.href.clone()
    };
    let text = book.text(&next_href)?.ok_or(INVALID)?;
    let offset = if action == "next" {
        0
    } else {
        command.offset.unwrap_or(state.resume_offset)
    };
    require_point(&text, offset)?;
    let mut update = plan(state, actor, command, now, handover, next_href, offset);
    let bookmark = BOOKMARKS.contains(&action) || (action == "heartbeat" && state.playing);
    if bookmark {
        update.checkpoint_revision = book
            .save_place(&update.href, offset, state.checkpoint_revision)?
            .ok_or(Failure("shared_checkpoint_conflict"))?;
    }
    let read = observed(state, command, now, &text, offset, update.checkpoint_revision, book)?;
    if action == "heartbeat"
        && let Some(read) = &read
    {
        update.evidence_offset = Some(read.range.end);
        update.evidence_at = Some(now);
    }
    Ok(Outcome::Changed {
        update: Box::new(update),
        read,
    })
}

/// Whether `actor` may send `command` now: the session's epoch and revision, then the action's own right. `true` when
/// the writer changes hands (an offer accepted, or the browser reclaiming a session whose lease ran out).
fn admit(state: &Session, actor: &str, command: &Command, now: i64) -> Result<bool, Failure> {
    if state.epoch != command.epoch || state.revision != command.revision {
        return Err(CONFLICT);
    }
    let live = state.lease_until > now;
    let pending = state.pending_at(now);
    let writer = actor == state.writer && live;
    let takeover = command.action == "accept" && pending == Some(actor) && live;
    let reclaim = command.action == "reclaim" && actor == "web" && !live;
    let permitted = match command.action.as_str() {
        "accept" => takeover,
        "reclaim" => reclaim,
        "heartbeat" | "cancel_offer" => writer,
        _ => writer && pending.is_none(),
    };
    if permitted {
        Ok(takeover || reclaim)
    } else {
        Err(CONFLICT)
    }
}

/// The row after `command`, before the place is saved and the reading observed.
fn plan(
    state: &Session,
    actor: &str,
    command: &Command,
    now: i64,
    handover: bool,
    href: String,
    offset: i32,
) -> Update {
    let action = command.action.as_str();
    let heartbeat = action == "heartbeat";
    let playing = match action {
        "play" => true,
        "speed" | "heartbeat" => state.playing,
        _ => false,
    };
    let pending = match action {
        "offer" => Some(if actor == "web" { "tv" } else { "web" }.to_owned()),
        "heartbeat" => state.pending_at(now).map(str::to_owned),
        _ => None,
    };
    let pending_until = pending.as_ref().map(|_| {
        if action == "offer" {
            now + LEASE_MILLIS
        } else {
            state.pending_until
        }
    });
    let (evidence_offset, evidence_at) = if action == "play" || (action == "speed" && playing) {
        (Some(offset), Some(now))
    } else if heartbeat && playing {
        (state.evidence_offset, state.evidence_at)
    } else {
        (None, None)
    };
    Update {
        href,
        offset: if heartbeat { state.offset } else { offset },
        wpm: command.wpm.unwrap_or(state.wpm),
        playing,
        started_at: if heartbeat { state.started_at } else { now },
        writer: if handover {
            actor.to_owned()
        } else {
            state.writer.clone()
        },
        new_epoch: handover,
        revision: state.revision.wrapping_add(1),
        lease_until: now + LEASE_MILLIS,
        pending,
        pending_until,
        checkpoint_revision: state.checkpoint_revision,
        resume_offset: if heartbeat && !state.playing {
            state.resume_offset
        } else {
            offset
        },
        evidence_offset,
        evidence_at,
    }
}

/// The stretch a playing session's command reports as watched (`observedEnd`), when it counts as read: from where the
/// last observation ended, past it and not past the new place (the section's end for `finish`), watched at least as
/// long as reading it takes at the session's speed, and with the reader's place still the one the session knows.
fn observed<B: SharedBook>(
    state: &Session,
    command: &Command,
    now: i64,
    text: &str,
    offset: i32,
    base: i32,
    book: &mut B,
) -> Result<Option<Read>, B::Error> {
    let (Some(end), Some(start), Some(at)) = (command.observed_end, state.evidence_offset, state.evidence_at) else {
        return Ok(None);
    };
    if !state.playing || !OBSERVING.contains(&command.action.as_str()) || book.place_revision()? != base {
        return Ok(None);
    }
    let units = units(text);
    let maximum = if command.action == "finish" {
        length(&units)
    } else {
        offset
    };
    if end <= start || end > maximum {
        return Ok(None);
    }
    // The table keeps the speed between 60 and 2400 words a minute.
    let per_word = 60_000 / state.wpm.max(1);
    let counts = reading_dwell(&units, start, end, per_word, MILLIS_PER_32_UNITS).is_ok_and(|dwell| now - at >= dwell);
    Ok(counts.then(|| Read {
        href: state.href.clone(),
        text: text.to_owned(),
        range: ReadRange { start, end },
        elapsed: now - at,
    }))
}
