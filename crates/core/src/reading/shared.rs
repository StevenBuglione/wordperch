use std::fmt::Write as _;

use super::anchor::valid_offsets;
use super::coverage::ReadRange;
use super::evidence::reading_dwell;
use super::{Failure, length, units};

pub const LEASE_MILLIS: i64 = 30_000;
pub const RECEIPTS_KEPT: i32 = 1_024;
const MILLIS_PER_32_UNITS: i32 = 25;

const POSITIONED: [&str; 6] = ["heartbeat", "pause", "offer", "finish", "speed", "cancel_offer"];
const UNPOSITIONED: [&str; 4] = ["play", "accept", "reclaim", "next"];
const BOOKMARKS: [&str; 4] = ["pause", "offer", "finish", "next"];
const OBSERVING: [&str; 5] = ["heartbeat", "pause", "offer", "speed", "finish"];

const INVALID: Failure = Failure("invalid_anchor");
const CONFLICT: Failure = Failure("shared_writer_conflict");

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
    pub writer: String,
    pub epoch: String,
    pub revision: i32,
    pub pending: Option<String>,
    pub pending_until: i64,
    pub lease_until: i64,
    pub boot: String,
    pub checkpoint_revision: i32,
    pub resume_offset: i32,
    pub evidence_offset: Option<i32>,
    pub evidence_at: Option<i64>,
}

impl Session {
    pub fn pending_at(&self, now: i64) -> Option<&str> {
        self.pending.as_deref().filter(|_| self.pending_until > now)
    }

    pub fn stale(&self, boot: &str, now: i64) -> bool {
        !(self.boot == boot && (self.lease_until > now || !self.playing))
    }
}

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

pub fn require_point(text: &str, offset: i32) -> Result<(), Failure> {
    let units = units(text);
    if offset >= length(&units) || !valid_offsets(&units, offset, offset) {
        return Err(INVALID);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub actor: String,
    pub request: String,
    pub revision: i32,
}

pub trait SharedBook {
    type Error: From<Failure>;
    fn writer_busy(&mut self) -> Result<bool, Self::Error>;
    fn next_section(&mut self, href: &str) -> Result<Option<String>, Self::Error>;
    fn text(&mut self, href: &str) -> Result<Option<String>, Self::Error>;
    fn save_place(&mut self, href: &str, offset: i32, base: i32) -> Result<Option<i32>, Self::Error>;
    fn place_revision(&mut self) -> Result<i32, Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub href: String,
    pub offset: i32,
    pub wpm: i32,
    pub playing: bool,
    pub started_at: i64,
    pub writer: String,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub href: String,
    pub text: String,
    pub range: ReadRange,
    pub elapsed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Replayed(i32),
    Changed { update: Box<Update>, read: Option<Read> },
}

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
    let step = Change {
        state,
        actor,
        command,
        now,
    };
    let mut update = plan(step, handover, next_href, offset);
    let bookmark = BOOKMARKS.contains(&action) || (action == "heartbeat" && state.playing);
    if bookmark {
        update.checkpoint_revision = book
            .save_place(&update.href, offset, state.checkpoint_revision)?
            .ok_or(Failure("shared_checkpoint_conflict"))?;
    }
    let read = observed(step, &text, offset, update.checkpoint_revision, book)?;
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

#[derive(Clone, Copy)]
struct Change<'a> {
    state: &'a Session,
    actor: &'a str,
    command: &'a Command,
    now: i64,
}

fn plan(step: Change<'_>, handover: bool, href: String, offset: i32) -> Update {
    let Change {
        state,
        actor,
        command,
        now,
    } = step;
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

fn observed<B: SharedBook>(
    step: Change<'_>,
    text: &str,
    offset: i32,
    base: i32,
    book: &mut B,
) -> Result<Option<Read>, B::Error> {
    let Change {
        state, command, now, ..
    } = step;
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
    let per_word = 60_000 / state.wpm.max(1);
    let counts = reading_dwell(&units, start, end, per_word, MILLIS_PER_32_UNITS).is_ok_and(|dwell| now - at >= dwell);
    Ok(counts.then(|| Read {
        href: state.href.clone(),
        text: text.to_owned(),
        range: ReadRange { start, end },
        elapsed: now - at,
    }))
}
