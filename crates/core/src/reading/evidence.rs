use super::anchor::valid_offsets;
use super::coverage::{ReadRange, merge_read_ranges};
use super::{Failure, at, is_blank, length, units, visible_runs};

pub const LEASE_MILLIS: i64 = 30_000;
pub const MAX_UNITS_PER_BATCH: i32 = 2_048;
pub const FASTEST_DWELL_MILLIS: i32 = 50;
pub const MAX_BATCH_MILLIS: i64 = 180_000;
pub const SLOWEST_MILLIS_PER_WORD: i64 = 1_200;

const INVALID: Failure = Failure("invalid_anchor");

pub fn reading_dwell(
    text: &[u16],
    start: i32,
    end: i32,
    millis_per_word: i32,
    millis_per_32_units: i32,
) -> Result<i64, Failure> {
    let span = i64::from(end) - i64::from(start);
    if !(1..=i64::from(MAX_UNITS_PER_BATCH)).contains(&span) || !valid_offsets(text, start, end) {
        return Err(INVALID);
    }
    let words = i64::try_from(visible_runs(text.get(at(start)..at(end)).unwrap_or_default())).unwrap_or(i64::MAX);
    if words == 0 {
        return Err(INVALID);
    }
    Ok((words * i64::from(millis_per_word)).max((span + 31) / 32 * i64::from(millis_per_32_units)))
}

pub fn writer_start(
    text: Option<&str>,
    offset: i32,
    base_revision: i32,
    checkpoint_revision: i32,
    busy: bool,
) -> Result<i32, Failure> {
    let text = units(text.ok_or(INVALID)?);
    if !valid_offsets(&text, offset, offset) || offset == length(&text) {
        return Err(INVALID);
    }
    if checkpoint_revision != base_revision {
        return Err(Failure("reading_revision_changed"));
    }
    if busy {
        return Err(Failure("reading_writer_busy"));
    }
    Ok(if is_blank(text.get(..at(offset)).unwrap_or_default()) {
        0
    } else {
        offset
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriterRow {
    pub edition: String,
    pub href: String,
    pub epoch: String,
    pub server_epoch: String,
    pub session: Vec<u8>,
    pub revision: i32,
    pub next: i32,
    pub sequence: i32,
    pub last_end: i32,
    pub last_batch: Option<String>,
    pub recorded: i64,
    pub expires: i64,
}

impl WriterRow {
    pub fn is_current(&self, boot: &str, now: i64, session_current: bool) -> bool {
        self.server_epoch == boot && self.expires > now && session_current
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingBatch {
    pub epoch: String,
    pub sequence: i32,
    pub end: i32,
    pub operation_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingAck {
    pub sequence: i32,
    pub end: i32,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acknowledgement {
    Replayed(ReadingAck),
    Recorded {
        range: ReadRange,
        elapsed: i64,
        ack: ReadingAck,
    },
}

fn same_session(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriterClaim<'a> {
    pub boot: &'a str,
    pub session: &'a [u8],
    pub edition: &'a str,
}

pub fn acknowledge(
    row: Option<&WriterRow>,
    claim: WriterClaim<'_>,
    batch: &ReadingBatch,
    checkpoint_revision: i32,
    text: Option<&str>,
    now: i64,
) -> Result<Acknowledgement, Failure> {
    let WriterClaim { boot, session, edition } = claim;
    let writer = row
        .filter(|w| {
            w.server_epoch == boot
                && w.expires > now
                && w.epoch == batch.epoch
                && w.edition == edition
                && same_session(&w.session, session)
        })
        .ok_or(Failure("reading_writer_expired"))?;
    let conflict = Failure("reading_batch_conflict");
    let replay = writer.last_batch.as_deref() == Some(batch.operation_id.as_str());
    if batch.sequence == writer.sequence {
        return if replay && batch.end == writer.last_end {
            Ok(Acknowledgement::Replayed(ReadingAck {
                sequence: writer.sequence,
                end: writer.last_end,
                expires_at: writer.expires,
            }))
        } else {
            Err(conflict)
        };
    }
    if i64::from(batch.sequence) != i64::from(writer.sequence) + 1 || replay {
        return Err(conflict);
    }
    if checkpoint_revision != writer.revision {
        return Err(Failure("reading_revision_changed"));
    }
    let text = units(text.ok_or(INVALID)?);
    let dwell = reading_dwell(
        &text,
        writer.next,
        batch.end,
        FASTEST_DWELL_MILLIS,
        FASTEST_DWELL_MILLIS,
    )?;
    let elapsed = now - writer.recorded;
    if elapsed < dwell {
        return Err(Failure("reading_batch_too_early"));
    }
    Ok(Acknowledgement::Recorded {
        range: ReadRange {
            start: writer.next,
            end: batch.end,
        },
        elapsed,
        ack: ReadingAck {
            sequence: batch.sequence,
            end: batch.end,
            expires_at: now + LEASE_MILLIS,
        },
    })
}

pub fn merged_range(text: &[u16], overlapping: &[ReadRange], incoming: ReadRange) -> Option<ReadRange> {
    let mut all = overlapping.to_vec();
    all.push(incoming);
    match merge_read_ranges(text, &all)?.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingTime {
    pub hour: i64,
    pub millis: i64,
    pub words: i64,
}

pub fn reading_time(text: &str, start: i32, end: i32, elapsed_millis: i64, now_millis: i64) -> Option<ReadingTime> {
    let text = units(text);
    if end <= start || start < 0 || end > length(&text) {
        return None;
    }
    let words = i64::try_from(visible_runs(text.get(at(start)..at(end)).unwrap_or_default())).unwrap_or(i64::MAX);
    if words == 0 {
        return None;
    }
    let millis = elapsed_millis.clamp(0, MAX_BATCH_MILLIS.min(words * SLOWEST_MILLIS_PER_WORD));
    Some(ReadingTime {
        hour: now_millis / 3_600_000,
        millis,
        words,
    })
}
