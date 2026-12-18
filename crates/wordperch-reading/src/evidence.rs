//! What a reader has confirmed reading (Kotlin `reading/ReadingEvidence.kt` and `reading/ChapterCompletion.kt`): how
//! far their gap-free reading reaches, their ranges in a section, the chapters they completed, and the writer leases
//! that report the reading. The rules are `wordperch_domain::reading`'s; this reads and writes the rows.
//!
//! A lease is live only for the boot ID it was written under (S10). Behind the front door both servers use the one
//! the front door made for this start (`WORDPERCH_BOOT_ID`), so a lease either server took is live to the other.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::{Error, Result};
use wordperch_domain::reading::chapters::{self, ChapterSection, CompletedChapter, EditionKind};
use wordperch_domain::reading::coverage::ReadRange;
use wordperch_domain::reading::evidence::{self as rules, Acknowledgement, ReadingAck, ReadingBatch, WriterRow};
use wordperch_domain::reading::reach::{ConfirmedReach, EvidenceSection, ReadingReach};
use wordperch_domain::reading::{ConfirmedRange, Failure};
use wordperch_library::events;

use crate::position;

/// The text version of a comic or manga, read page by page (`COMIC_TEXT_VERSION`).
const COMIC_TEXT_VERSION: &str = "wp-comic-1";

/// `evidenceText`: a section's text, refused `invalid_anchor` when the edition hasn't it.
pub fn evidence_text(db: &Connection, edition: &str, href: &str) -> Result<String> {
    position::section_text(db, edition, href)?.ok_or(Error::Failure("invalid_anchor"))
}

/// Every range the reader confirmed in `edition`, in the table's order.
fn ranges(db: &Connection, user: &str, edition: &str) -> Result<Vec<ConfirmedRange>> {
    Ok(db
        .prepare(
            "SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE principal_id=? AND edition_id=?",
        )?
        .query_map(params![user, edition], |r| {
            Ok(ConfirmedRange {
                href: r.get(0)?,
                start: r.get(1)?,
                end: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// `confirmedReach`: how far the reader's gap-free reading reaches in `edition`.
pub fn confirmed_reach(db: &Connection, user: &str, edition: &str) -> Result<ConfirmedReach> {
    let sections: Vec<EvidenceSection> = db
        .prepare(
            "SELECT href, max(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href ORDER BY min(spine_index)",
        )?
        .query_map([edition], |r| {
            Ok(EvidenceSection {
                href: r.get(0)?,
                end: r.get::<_, Option<i32>>(1)?.unwrap_or(0),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let ranges = ranges(db, user, edition)?;
    ConfirmedReach::of(sections, &ranges, |href| evidence_text(db, edition, href))
}

/// `confirmedReach(...).view()`: the reach as a client is told it.
pub fn reach(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
    Ok(confirmed_reach(db, user, edition)?.view())
}

/// `confirmedEvidence`: the reader's ranges in section `href`, by start, at most 1000. Refused `invalid_anchor` for a
/// section the edition hasn't.
pub fn ranges_in(db: &Connection, user: &str, edition: &str, href: &str) -> Result<Vec<ConfirmedRange>> {
    evidence_text(db, edition, href)?;
    Ok(db
        .prepare(
            "SELECT start_utf16,end_utf16 FROM confirmed_reading_range
             WHERE principal_id=? AND edition_id=? AND href=? ORDER BY start_utf16 LIMIT 1000",
        )?
        .query_map(params![user, edition, href], |r| {
            Ok(ConfirmedRange {
                href: href.to_owned(),
                start: r.get(0)?,
                end: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// The edition's sections in reading order, each with where its blocks end. A section's text is read only where
/// `readThrough` needs it: when the reader's prefix of it ends inside its blocks.
fn chapter_sections(db: &Connection, edition: &str, ranges: &[ConfirmedRange]) -> Result<Vec<ChapterSection>> {
    let ends: HashMap<String, i32> = db
        .prepare("SELECT href, MAX(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get::<_, Option<i32>>(1)?)))?
        .filter_map(|row| row.map(|(href, end)| end.map(|e| (href, e))).transpose())
        .collect::<rusqlite::Result<_>>()?;
    let mut prefixes: HashMap<&str, i32> = HashMap::new();
    for range in ranges.iter().filter(|r| r.start == 0) {
        let prefix = prefixes.entry(range.href.as_str()).or_insert(0);
        *prefix = (*prefix).max(range.end);
    }
    let mut sections = Vec::new();
    for href in position::section_hrefs(db, edition)? {
        let end = ends.get(&href).copied();
        let prefix = prefixes.get(href.as_str()).copied().unwrap_or(0);
        let needed = end.is_some_and(|end| prefix > 0 && prefix < end);
        let text = if needed {
            evidence_text(db, edition, &href)?
        } else {
            String::new()
        };
        sections.push(ChapterSection { href, text, end });
    }
    Ok(sections)
}

/// The reader's recorded completions in `edition`.
fn recorded(db: &Connection, user: &str, edition: &str) -> Result<Vec<CompletedChapter>> {
    Ok(db
        .prepare(
            "SELECT href, completed_at, mode FROM reader_chapter_completion WHERE principal_id=? AND edition_id=?",
        )?
        .query_map(params![user, edition], |r| {
            Ok(CompletedChapter {
                href: r.get(0)?,
                at: r.get(1)?,
                mode: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// `completedChapters`: the chapters the reader completed in `edition`, in reading order.
pub fn completed_chapters(db: &Connection, user: &str, edition: &str) -> Result<Vec<CompletedChapter>> {
    let ranges = ranges(db, user, edition)?;
    let sections = chapter_sections(db, edition, &ranges)?;
    Ok(chapters::completed_chapters(
        &sections,
        &ranges,
        &recorded(db, user, edition)?,
    ))
}

/// `completeChapter`: records `href` as completed in `mode` at `now` once it is read through, keeping the first
/// completion, and raises `chapter.completed` for the reader's automations when the record changed.
pub fn complete_chapter(
    db: &Connection,
    user: &str,
    edition: &str,
    href: &str,
    mode: &str,
    now: i64,
) -> Result<Vec<CompletedChapter>> {
    let ranges = ranges(db, user, edition)?;
    let sections = chapter_sections(db, edition, &ranges)?;
    let comic = db
        .query_row("SELECT text_version FROM reading_edition WHERE id=?", [edition], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten()
        .is_some_and(|v| v == COMIC_TEXT_VERSION);
    let place = if comic {
        position::checkpoint(db, user, edition)?.map(|c| c.href)
    } else {
        None
    };
    let kind = if comic {
        EditionKind::Comic {
            place: place.as_deref(),
        }
    } else {
        EditionKind::Text
    };
    let recorded = recorded(db, user, edition)?;
    let completion = chapters::complete_chapter(&sections, &ranges, &recorded, kind, href, mode, now)
        .map_err(|Failure(code)| Error::Failure(code))?;
    if let Some(changed) = &completion.changed {
        db.execute(
            "INSERT INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode) VALUES(?,?,?,?,?)
             ON CONFLICT(principal_id, edition_id, href) DO UPDATE SET completed_at=excluded.completed_at, mode=excluded.mode
             WHERE reader_chapter_completion.mode='coverage'",
            params![user, edition, changed.href, changed.at, changed.mode],
        )?;
        if let Some(book) = position::book_of(db, edition)? {
            let data = format!(
                "{{\"href\":{},\"edition\":{}}}",
                serde_json::Value::from(href),
                serde_json::Value::from(edition)
            );
            events::emit(
                db,
                user,
                events::CHAPTER_COMPLETED,
                &format!("{book}/{href}"),
                &book,
                &data,
                now,
            )?;
        }
    }
    completed_chapters(db, user, edition)
}

/// The reader's evidence writer lease, if any (`reading_evidence_writer`).
pub fn writer(db: &Connection, user: &str) -> Result<Option<WriterRow>> {
    Ok(db
        .query_row(
            "SELECT edition_id,href,epoch,server_epoch,session_verifier,checkpoint_revision,next_offset,sequence,
                last_end,last_batch,last_recorded_ms,expires_ms FROM reading_evidence_writer WHERE principal_id=?",
            [user],
            |r| {
                Ok(WriterRow {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    epoch: r.get(2)?,
                    server_epoch: r.get(3)?,
                    session: wordperch_accounts::reader::column_bytes(r.get_ref(4)?),
                    revision: r.get(5)?,
                    next: r.get(6)?,
                    sequence: r.get(7)?,
                    last_end: r.get(8)?,
                    last_batch: r.get(9)?,
                    recorded: r.get(10)?,
                    expires: r.get(11)?,
                })
            },
        )
        .optional()?)
}

/// `readingSessionIsCurrent`: the reader's own session, or a TV paired to them, is live at `now_ms`.
pub fn reading_session_current(db: &Connection, user: &str, session: &[u8], now_ms: i64) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM reader_session WHERE reader_id=?1 AND verifier=?2 AND expiry>?3
             UNION ALL SELECT 1 FROM display_device WHERE principal_id=?1 AND verifier=?2 AND expires_at>?3",
            params![user, session, now_ms / 1000],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// `soloWriterActive`: whether the reader holds a live evidence writer lease under `boot` at `now_ms`.
pub fn solo_writer_active(db: &Connection, user: &str, boot: &str, now_ms: i64) -> Result<bool> {
    let Some(row) = writer(db, user)? else {
        return Ok(false);
    };
    // The session is asked only for a lease of this boot that hasn't run out, as Kotlin's `&&` does.
    if row.server_epoch != boot || row.expires <= now_ms {
        return Ok(false);
    }
    let session = reading_session_current(db, user, &row.session, now_ms)?;
    Ok(row.is_current(boot, now_ms, session))
}

/// `sharedWriterActive`: whether a shared session of the reader's plays under `boot` at `now_ms`, its lease live.
pub fn shared_writer_active(db: &Connection, user: &str, boot: &str, now_ms: i64) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM shared_reading r JOIN reader_session s ON r.owner_session=s.verifier
             JOIN display_device d ON r.display_id=d.id
             WHERE s.reader_id=? AND r.boot=? AND r.lease_ms>? AND s.expiry>? AND d.expires_at>? AND r.playing=1",
            params![user, boot, now_ms, now_ms / 1000, now_ms / 1000],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// A writer lease just taken (`ReadingWriter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub epoch: String,
    pub expires_at: i64,
    pub offset: i32,
}

/// What a lease starts from: the section, the place in it and the place's revision the device read it at.
#[derive(Debug, Clone, Copy)]
pub struct Start<'a> {
    pub href: &'a str,
    pub offset: i32,
    pub base_revision: i32,
}

/// `EvidenceWriter.start`: the reader's device in `session` takes the reader's one writer lease, on `edition` under
/// `boot`, with the new `epoch`. Refused `invalid_anchor` for a place not in the section, `reading_revision_changed`
/// when the place moved since the device read it, and `reading_writer_busy` while a shared session plays or another
/// lease is live (any edition, any session).
#[expect(
    clippy::too_many_arguments,
    reason = "Kotlin's own arguments, with the boot and the new epoch"
)]
pub fn start_writer(
    db: &Connection,
    user: &str,
    session: &[u8],
    edition: &str,
    start: Start<'_>,
    now_ms: i64,
    boot: &str,
    epoch: &str,
) -> Result<Lease> {
    let text = position::section_text(db, edition, start.href)?;
    let revision = position::checkpoint(db, user, edition)?.map_or(0, |c| c.revision);
    let busy = shared_writer_active(db, user, boot, now_ms)? || solo_writer_active(db, user, boot, now_ms)?;
    let offset = rules::writer_start(text.as_deref(), start.offset, start.base_revision, revision, busy)?;
    let expires = now_ms + rules::LEASE_MILLIS;
    db.execute(
        "INSERT OR REPLACE INTO reading_evidence_writer VALUES(?,?,?,?,?,?,?,?,0,?,NULL,?,?)",
        params![
            user,
            edition,
            start.href,
            epoch,
            boot,
            session,
            start.base_revision,
            offset,
            offset,
            now_ms,
            expires
        ],
    )?;
    Ok(Lease {
        epoch: epoch.to_owned(),
        expires_at: expires,
        offset,
    })
}

/// `EvidenceWriter.acknowledge`: the next batch of the lease `session` holds on `edition` under `boot`. A batch
/// accepted is saved as a confirmed range and added to the reader's reading time, and moves the lease on.
pub fn acknowledge(
    db: &Connection,
    user: &str,
    session: &[u8],
    edition: &str,
    batch: &ReadingBatch,
    now_ms: i64,
    boot: &str,
) -> Result<ReadingAck> {
    let row = writer(db, user)?;
    let revision = position::checkpoint(db, user, edition)?.map_or(0, |c| c.revision);
    let text = match &row {
        Some(row) => position::section_text(db, edition, &row.href)?,
        None => None,
    };
    let decided = rules::acknowledge(
        row.as_ref(),
        boot,
        session,
        edition,
        batch,
        revision,
        text.as_deref(),
        now_ms,
    )?;
    let (range, elapsed, ack) = match decided {
        Acknowledgement::Replayed(ack) => return Ok(ack),
        Acknowledgement::Recorded { range, elapsed, ack } => (range, elapsed, ack),
    };
    let (href, text) = (row.map_or_else(String::new, |r| r.href), text.unwrap_or_default());
    save_range(db, user, edition, &href, &text, range)?;
    record_time(db, user, edition, &text, range, elapsed, now_ms)?;
    db.execute(
        "UPDATE reading_evidence_writer SET next_offset=?,sequence=?,last_end=?,last_batch=?,last_recorded_ms=?,expires_ms=?
         WHERE principal_id=?",
        params![
            batch.end,
            batch.sequence,
            batch.end,
            batch.operation_id,
            now_ms,
            ack.expires_at,
            user
        ],
    )?;
    Ok(ack)
}

/// `countReadToPlace`: the reader says they've read everything before their saved place in `edition`, so it is saved
/// as read, section by section up to the place; refused `reading_place_required` without one. The reach after.
pub fn count_read_to_place(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
    let place = position::checkpoint(db, user, edition)?.ok_or(Error::Failure("reading_place_required"))?;
    let hrefs = position::section_hrefs(db, edition)?;
    let ranges = wordperch_domain::reading::reach::read_to_place::<Error>(
        &hrefs,
        Some((place.href.as_str(), place.offset)),
        |href| evidence_text(db, edition, href),
    )?;
    for range in ranges {
        let text = evidence_text(db, edition, &range.href)?;
        save_range(
            db,
            user,
            edition,
            &range.href,
            &text,
            ReadRange {
                start: range.start,
                end: range.end,
            },
        )?;
    }
    Ok(confirmed_reach(db, user, edition)?.view())
}

/// `EvidenceWriter.stop`: ends the lease `epoch` that `session` holds on `edition`, if it does.
pub fn stop_writer(db: &Connection, user: &str, session: &[u8], edition: &str, epoch: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reading_evidence_writer WHERE principal_id=? AND session_verifier=? AND edition_id=? AND epoch=?",
        params![user, session, edition, epoch],
    )?;
    Ok(())
}

/// `saveRange`: `incoming` joins the ranges it touches in section `href`, which are replaced by the one merged range.
pub fn save_range(
    db: &Connection,
    user: &str,
    edition: &str,
    href: &str,
    text: &str,
    incoming: ReadRange,
) -> Result<()> {
    const OVERLAPS: &str = "principal_id=? AND edition_id=? AND href=? AND end_utf16>=? AND start_utf16<=?";
    let bound = params![user, edition, href, incoming.start, incoming.end];
    let overlapping: Vec<ReadRange> = db
        .prepare(&format!(
            "SELECT start_utf16,end_utf16 FROM confirmed_reading_range WHERE {OVERLAPS}"
        ))?
        .query_map(bound, |r| {
            Ok(ReadRange {
                start: r.get(0)?,
                end: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let units = wordperch_domain::reading::units(text);
    // `checkNotNull(mergeReadRanges(...)).single()`: unreachable for ranges the writer checked.
    let merged =
        rules::merged_range(&units, &overlapping, incoming).ok_or(Error::Internal("Required value was null."))?;
    db.execute(&format!("DELETE FROM confirmed_reading_range WHERE {OVERLAPS}"), bound)?;
    db.execute(
        "INSERT INTO confirmed_reading_range VALUES(?,?,?,?,?)",
        params![user, edition, href, merged.start, merged.end],
    )?;
    Ok(())
}

/// `ReadingStatsStore.record`: adds the words of `range` in `text`, read over `elapsed` milliseconds, to the reader's
/// reading time for the edition's book in the hour of `now_ms`.
pub fn record_time(
    db: &Connection,
    user: &str,
    edition: &str,
    text: &str,
    range: ReadRange,
    elapsed: i64,
    now_ms: i64,
) -> Result<()> {
    let Some(time) = rules::reading_time(text, range.start, range.end, elapsed, now_ms) else {
        return Ok(());
    };
    let Some(book) = position::book_of(db, edition)? else {
        return Ok(());
    };
    db.execute(
        "INSERT INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES(?,?,?,?,?)
         ON CONFLICT(principal_id, book_id, hour) DO UPDATE SET
            millis=MIN(3600000, reader_reading_time.millis + excluded.millis), words=reader_reading_time.words + excluded.words",
        params![user, book, time.hour, time.millis, time.words],
    )?;
    Ok(())
}
