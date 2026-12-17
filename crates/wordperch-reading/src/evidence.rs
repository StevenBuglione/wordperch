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
use wordperch_domain::reading::evidence::WriterRow;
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
