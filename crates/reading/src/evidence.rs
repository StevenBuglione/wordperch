mod service;
mod study;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::chapters::{self, ChapterSection, CompletedChapter, EditionKind};
use wordperch_core::reading::coverage::ReadRange;
use wordperch_core::reading::evidence::{self as rules, Acknowledgement, ReadingAck, ReadingBatch, WriterRow};
use wordperch_core::reading::reach::{ConfirmedReach, EvidenceSection, ReadingReach};
use wordperch_core::reading::{ConfirmedRange, Failure};
use wordperch_library_api::events;
use wordperch_store::{Error, Result};

use crate::position;
pub use wordperch_reading_api::evidence::{Lease, Start, Writer};

const COMIC_TEXT_VERSION: &str = "wp-comic-1";

pub fn evidence_text(db: &Connection, edition: &str, href: &str) -> Result<String> {
    position::section_text(db, edition, href)?.ok_or(Error::Failure("invalid_anchor"))
}

fn ranges(db: &Connection, user: &str, edition: &str) -> Result<Vec<ConfirmedRange>> {
    Ok(db
        .prepare_cached(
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

pub fn confirmed_reach(db: &Connection, user: &str, edition: &str) -> Result<ConfirmedReach> {
    let sections: Vec<EvidenceSection> = db
        .prepare_cached(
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

pub fn reach(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
    Ok(confirmed_reach(db, user, edition)?.view())
}

pub fn ranges_in(db: &Connection, user: &str, edition: &str, href: &str) -> Result<Vec<ConfirmedRange>> {
    evidence_text(db, edition, href)?;
    Ok(db
        .prepare_cached(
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

fn chapter_sections(db: &Connection, edition: &str, ranges: &[ConfirmedRange]) -> Result<Vec<ChapterSection>> {
    let ends: HashMap<String, i32> = db
        .prepare_cached("SELECT href, MAX(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href")?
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

fn recorded(db: &Connection, user: &str, edition: &str) -> Result<Vec<CompletedChapter>> {
    Ok(db
        .prepare_cached(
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

pub fn completed_chapters(db: &Connection, user: &str, edition: &str) -> Result<Vec<CompletedChapter>> {
    let ranges = ranges(db, user, edition)?;
    let sections = chapter_sections(db, edition, &ranges)?;
    Ok(chapters::completed_chapters(
        &sections,
        &ranges,
        &recorded(db, user, edition)?,
    ))
}

pub fn complete_chapter<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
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
        .query_row_cached("SELECT text_version FROM reading_edition WHERE id=?", [edition], |r| {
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
    let progress = chapters::ChapterProgress {
        sections: &sections,
        ranges: &ranges,
        recorded: &recorded,
    };
    let completion =
        chapters::complete_chapter(progress, kind, href, mode, now).map_err(|Failure(code)| Error::Failure(code))?;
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
            let event = events::Event {
                principal: user,
                kind: events::CHAPTER_COMPLETED,
                subject: &format!("{book}/{href}"),
                book: &book,
                data: &data,
            };
            L::emit_event(db, event, now)?;
        }
    }
    completed_chapters(db, user, edition)
}

pub fn writer(db: &Connection, user: &str) -> Result<Option<WriterRow>> {
    Ok(db
        .query_row_cached(
            "SELECT edition_id,href,epoch,server_epoch,session_verifier,checkpoint_revision,next_offset,sequence,
                last_end,last_batch,last_recorded_ms,expires_ms FROM reading_evidence_writer WHERE principal_id=?",
            [user],
            |r| {
                Ok(WriterRow {
                    edition: r.get(0)?,
                    href: r.get(1)?,
                    epoch: r.get(2)?,
                    server_epoch: r.get(3)?,
                    session: wordperch_store::column_bytes(r.get_ref(4)?),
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

pub fn reading_session_current(db: &Connection, user: &str, session: &[u8], now_ms: i64) -> Result<bool> {
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM reader_session WHERE reader_id=?1 AND verifier=?2 AND expiry>?3
             UNION ALL SELECT 1 FROM display_device WHERE principal_id=?1 AND verifier=?2 AND expires_at>?3",
            params![user, session, now_ms / 1000],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn solo_writer_active(db: &Connection, user: &str, boot: &str, now_ms: i64) -> Result<bool> {
    let Some(row) = writer(db, user)? else {
        return Ok(false);
    };
    if row.server_epoch != boot || row.expires <= now_ms {
        return Ok(false);
    }
    let session = reading_session_current(db, user, &row.session, now_ms)?;
    Ok(row.is_current(boot, now_ms, session))
}

pub fn shared_writer_active(db: &Connection, user: &str, boot: &str, now_ms: i64) -> Result<bool> {
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM shared_reading r JOIN reader_session s ON r.owner_session=s.verifier
             JOIN display_device d ON r.display_id=d.id
             WHERE s.reader_id=? AND r.boot=? AND r.lease_ms>? AND s.expiry>? AND d.expires_at>? AND r.playing=1",
            params![user, boot, now_ms, now_ms / 1000, now_ms / 1000],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn start_writer(
    db: &Connection,
    writer: Writer<'_>,
    start: Start<'_>,
    now_ms: i64,
    boot: &str,
    epoch: &str,
) -> Result<Lease> {
    let Writer { user, session, edition } = writer;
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

pub fn acknowledge(
    db: &Connection,
    writer: Writer<'_>,
    batch: &ReadingBatch,
    now_ms: i64,
    boot: &str,
) -> Result<ReadingAck> {
    let Writer { user, session, edition } = writer;
    let row = self::writer(db, user)?;
    let revision = position::checkpoint(db, user, edition)?.map_or(0, |c| c.revision);
    let text = match &row {
        Some(row) => position::section_text(db, edition, &row.href)?,
        None => None,
    };
    let claim = rules::WriterClaim { boot, session, edition };
    let decided = rules::acknowledge(row.as_ref(), claim, batch, revision, text.as_deref(), now_ms)?;
    let (range, elapsed, ack) = match decided {
        Acknowledgement::Replayed(ack) => return Ok(ack),
        Acknowledgement::Recorded { range, elapsed, ack } => (range, elapsed, ack),
    };
    let (href, text) = (row.map_or_else(String::new, |r| r.href), text.unwrap_or_default());
    save_range(db, user, edition, &href, &text, range)?;
    record_time(
        db,
        user,
        edition,
        Timed {
            text: &text,
            range,
            elapsed,
        },
        now_ms,
    )?;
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

pub fn count_read_to_place(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
    let place = position::checkpoint(db, user, edition)?.ok_or(Error::Failure("reading_place_required"))?;
    let hrefs = position::section_hrefs(db, edition)?;
    let ranges = wordperch_core::reading::reach::read_to_place::<Error>(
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

pub fn stop_writer(db: &Connection, user: &str, session: &[u8], edition: &str, epoch: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reading_evidence_writer WHERE principal_id=? AND session_verifier=? AND edition_id=? AND epoch=?",
        params![user, session, edition, epoch],
    )?;
    Ok(())
}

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
        .prepare_cached(&format!(
            "SELECT start_utf16,end_utf16 FROM confirmed_reading_range WHERE {OVERLAPS}"
        ))?
        .query_map(bound, |r| {
            Ok(ReadRange {
                start: r.get(0)?,
                end: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let units = wordperch_core::reading::units(text);
    let merged =
        rules::merged_range(&units, &overlapping, incoming).ok_or(Error::Internal("Required value was null."))?;
    db.execute(&format!("DELETE FROM confirmed_reading_range WHERE {OVERLAPS}"), bound)?;
    db.execute(
        "INSERT INTO confirmed_reading_range VALUES(?,?,?,?,?)",
        params![user, edition, href, merged.start, merged.end],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct Timed<'a> {
    pub text: &'a str,
    pub range: ReadRange,
    pub elapsed: i64,
}

pub fn record_time(db: &Connection, user: &str, edition: &str, read: Timed<'_>, now_ms: i64) -> Result<()> {
    let Timed { text, range, elapsed } = read;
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
