//! Confirmed reading evidence (`reading/ReadingEvidence.kt` `EvidenceWriter`, `readingDwell`, `saveRange`, and
//! `ReadingStatsStore.record`): one device at a time holds a writer lease on an edition and reports each stretch it
//! read; a stretch counts only after the time it takes to read it. Pinned by
//! `tests/fixtures/reading-rules/evidence.json`.

use super::anchor::valid_offsets;
use super::coverage::{ReadRange, merge_read_ranges};
use super::{Failure, at, is_blank, length, units, visible_runs};

/// How long a writer lease lasts after each batch, in milliseconds.
pub const LEASE_MILLIS: i64 = 30_000;
/// The longest stretch one batch may confirm, in UTF-16 units.
pub const MAX_UNITS_PER_BATCH: i32 = 2_048;
/// The fastest a reader's own device may read: milliseconds per word, and per 32 units.
pub const FASTEST_DWELL_MILLIS: i32 = 50;
/// A batch counts at most this long towards reading time.
pub const MAX_BATCH_MILLIS: i64 = 180_000;
/// 50 words a minute: slower than that, the rest of a batch was a pause.
pub const SLOWEST_MILLIS_PER_WORD: i64 = 1_200;

const INVALID: Failure = Failure("invalid_anchor");

/// `readingDwell`: the least time reading `start..end` of `text` takes, in milliseconds: `millis_per_word` for each
/// `\S+` run, and at least `millis_per_32_units` for each 32 units begun. Refused `invalid_anchor` for an empty or too
/// long stretch, an end inside a surrogate pair, or a stretch with no words.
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
    let words = i64::try_from(visible_runs(&text[at(start)..at(end)])).unwrap_or(i64::MAX);
    if words == 0 {
        return Err(INVALID);
    }
    Ok((words * i64::from(millis_per_word)).max((span + 31) / 32 * i64::from(millis_per_32_units)))
}

/// `EvidenceWriter.start`'s checks: the offset the new lease starts at in the section's `text` (`None`: the section
/// isn't in the edition). It must be a valid place before the end; text that is all blank before it starts the lease
/// at 0. `base_revision` must be the reader's current place's (`checkpoint_revision`, 0 for none); `busy` is whether
/// a shared session plays or another lease is current ([`WriterRow::is_current`]). The caller writes the lease.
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
    Ok(if is_blank(&text[..at(offset)]) { 0 } else { offset })
}

/// A reader's `reading_evidence_writer` row.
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
    /// Whether the lease still holds at `now`: written since this boot, not expired, and its session (the reader's
    /// own or a TV paired to them) still current.
    pub fn is_current(&self, boot: &str, now: i64, session_current: bool) -> bool {
        self.server_epoch == boot && self.expires > now && session_current
    }
}

/// One batch a writer reports (`ReadingBatch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingBatch {
    pub epoch: String,
    pub sequence: i32,
    pub end: i32,
    pub operation_id: String,
}

/// The answer to a batch (`ReadingAck`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingAck {
    pub sequence: i32,
    pub end: i32,
    pub expires_at: i64,
}

/// What acknowledging a batch does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acknowledgement {
    /// The batch was acknowledged before: answer it again and write nothing.
    Replayed(ReadingAck),
    /// Save `range` (merged as [`merged_range`] does), add [`reading_time`] for `elapsed` milliseconds, and move the
    /// writer on: `next_offset`, `sequence`, `last_end`, `last_batch`, `last_recorded_ms` = now, `expires_ms` =
    /// `ack.expires_at`.
    Recorded {
        range: ReadRange,
        elapsed: i64,
        ack: ReadingAck,
    },
}

fn same_session(a: &[u8], b: &[u8]) -> bool {
    // `MessageDigest.isEqual`: no early exit on the first difference.
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// `EvidenceWriter.acknowledge`'s decision for `batch` from the reader's `session` on `edition`. `row` is the reader's
/// writer row, `checkpoint_revision` their current place's (0 for none) and `text` the writer's section's text.
#[expect(
    clippy::too_many_arguments,
    reason = "every value the Kotlin method reads, as its own argument"
)]
pub fn acknowledge(
    row: Option<&WriterRow>,
    boot: &str,
    session: &[u8],
    edition: &str,
    batch: &ReadingBatch,
    checkpoint_revision: i32,
    text: Option<&str>,
    now: i64,
) -> Result<Acknowledgement, Failure> {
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

/// `saveRange`'s merge: `incoming` joined with the `overlapping` ranges already saved in its section (those with
/// `end >= incoming.start AND start <= incoming.end`), which the caller deletes before inserting the result. `None` when
/// a range is not valid in `text`.
pub fn merged_range(text: &[u16], overlapping: &[ReadRange], incoming: ReadRange) -> Option<ReadRange> {
    let mut all = overlapping.to_vec();
    all.push(incoming);
    match merge_read_ranges(text, &all)?.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// The reading time one accepted batch adds (`ReadingStatsStore.record`), to the hour `now_millis` falls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingTime {
    /// `now_millis / 3_600_000`.
    pub hour: i64,
    pub millis: i64,
    pub words: i64,
}

/// `ReadingStatsStore.record`'s batch: the words in `start..end` of `text` and the time read, capped at
/// [`MAX_BATCH_MILLIS`] and at [`SLOWEST_MILLIS_PER_WORD`] per word; `None` adds nothing. The caller upserts it into
/// `reader_reading_time` (millis capped at an hour) for the edition's book.
pub fn reading_time(text: &str, start: i32, end: i32, elapsed_millis: i64, now_millis: i64) -> Option<ReadingTime> {
    let text = units(text);
    if end <= start || start < 0 || end > length(&text) {
        return None;
    }
    let words = i64::try_from(visible_runs(&text[at(start)..at(end)])).unwrap_or(i64::MAX);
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
