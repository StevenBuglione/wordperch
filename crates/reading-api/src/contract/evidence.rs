use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::reading::ConfirmedRange;
use wordperch_core::reading::chapters::CompletedChapter;
use wordperch_core::reading::evidence::{ReadingAck, ReadingBatch};
use wordperch_core::reading::reach::ReadingReach;

use super::{
    EDITION, FIRST, FIRST_LENGTH, MISSING, NOW, OTHER, READER, SECOND, SECOND_LENGTH, SESSION, held, place, refused,
};
use crate::evidence::{Evidence, Lease, Start, Writer};
use crate::position::Position;

const BOOT: &str = "0123456789abcdef0123456789abcdef";
const EPOCH: &str = "7f6c1b2e-0000-4000-8000-000000000001";
const OTHER_SESSION: &[u8] = &[0xbb];
const LEASE: i64 = 30_000;

fn range(href: &str, start: i32, end: i32) -> ConfirmedRange {
    ConfirmedRange {
        href: href.to_owned(),
        start,
        end,
    }
}

fn listed(chapters: Vec<CompletedChapter>) -> Vec<(String, i64, String)> {
    chapters.into_iter().map(|c| (c.href, c.at, c.mode)).collect()
}

const fn writer(session: &[u8]) -> Writer<'_> {
    Writer {
        user: READER,
        session,
        edition: EDITION,
    }
}

fn batch(sequence: i32, end: i32, operation: &str) -> ReadingBatch {
    ReadingBatch {
        epoch: EPOCH.to_owned(),
        sequence,
        end,
        operation_id: operation.to_owned(),
    }
}

pub fn counting_to_the_place_confirms_the_reach<D: Db, R: Position<D> + Evidence<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    refused(
        "count without a place",
        R::count_read_to_place(db, READER, EDITION),
        "reading_place_required",
    )?;
    assert_eq!(
        held("reach before reading", R::reach(db, READER, EDITION))?,
        ReadingReach::default()
    );
    let before = held("confirmed before reading", R::confirmed_reach(db, READER, EDITION))?;
    assert_eq!((before.index, before.offset, before.done()), (0, 0, false));
    held(
        "save a place",
        R::save(db, READER, EDITION, "operation-0000001", 0, &place(SECOND, 4, None)),
    )?;
    let counted = held("count", R::count_read_to_place(db, READER, EDITION))?;
    let reached = ReadingReach {
        href: Some(SECOND.to_owned()),
        offset: 4,
        done: false,
    };
    assert_eq!(counted, reached);
    assert_eq!(held("reach", R::reach(db, READER, EDITION))?, reached);
    let confirmed = held("confirmed", R::confirmed_reach(db, READER, EDITION))?;
    assert_eq!((confirmed.index, confirmed.offset), (1, 4));
    assert_eq!(
        held("first ranges", R::ranges_in(db, READER, EDITION, FIRST))?,
        [range(FIRST, 0, FIRST_LENGTH)]
    );
    assert_eq!(
        held("second ranges", R::ranges_in(db, READER, EDITION, SECOND))?,
        [range(SECOND, 0, 4)]
    );
    refused(
        "ranges in a missing section",
        R::ranges_in(db, READER, EDITION, MISSING),
        "invalid_anchor",
    )?;
    let chapters = held("chapters", R::completed_chapters(db, READER, EDITION))?;
    assert_eq!(
        chapters
            .iter()
            .map(|c| (c.href.as_str(), c.mode.as_str()))
            .collect::<Vec<_>>(),
        [(FIRST, "coverage")]
    );
    assert_eq!(
        held("another reader", R::reach(db, OTHER, EDITION))?,
        ReadingReach::default()
    );
    assert!(held("evidence text", R::evidence_text(db, EDITION, SECOND))?.starts_with("Mara"));
    Ok(())
}

pub fn a_writer_acknowledges_its_batches_in_order<D: Db, R: Position<D> + Evidence<D>>(
    db: &D::Conn,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let now = NOW * 1000;
    let start = |base_revision: i32| Start {
        href: SECOND,
        offset: 0,
        base_revision,
    };
    refused(
        "start from a revision not saved",
        R::start_writer(db, writer(SESSION), start(1), now, BOOT, EPOCH),
        "reading_revision_changed",
    )?;
    assert_eq!(
        held(
            "start",
            R::start_writer(db, writer(SESSION), start(0), now, BOOT, EPOCH),
        )?,
        Lease {
            epoch: EPOCH.to_owned(),
            expires_at: now + LEASE,
            offset: 0,
        }
    );
    refused(
        "start a second writer",
        R::start_writer(db, writer(OTHER_SESSION), start(0), now, BOOT, EPOCH),
        "reading_writer_busy",
    )?;
    let acknowledge = |session: &[u8], batch: &ReadingBatch, at: i64, boot: &str| {
        R::acknowledge(db, writer(session), batch, at, boot)
    };
    let first = batch(1, 16, "batch-0000001");
    refused(
        "acknowledge too soon",
        acknowledge(SESSION, &first, now + 10, BOOT),
        "reading_batch_too_early",
    )?;
    let expected = ReadingAck {
        sequence: 1,
        end: 16,
        expires_at: now + 5_000 + LEASE,
    };
    assert_eq!(
        held("acknowledge", acknowledge(SESSION, &first, now + 5_000, BOOT))?,
        expected
    );
    assert_eq!(
        held("replay", acknowledge(SESSION, &first, now + 6_000, BOOT))?,
        expected
    );
    refused(
        "reuse the sequence",
        acknowledge(SESSION, &batch(1, 20, "batch-0000002"), now + 6_000, BOOT),
        "reading_batch_conflict",
    )?;
    let second = batch(2, 22, "batch-0000003");
    refused(
        "acknowledge from another session",
        acknowledge(OTHER_SESSION, &second, now + 9_000, BOOT),
        "reading_writer_expired",
    )?;
    refused(
        "acknowledge after a restart",
        acknowledge(SESSION, &second, now + 9_000, "fedcba9876543210fedcba9876543210"),
        "reading_writer_expired",
    )?;
    assert_eq!(
        held("ranges", R::ranges_in(db, READER, EDITION, SECOND))?,
        [range(SECOND, 0, 16)]
    );
    held("stop", R::stop_writer(db, READER, SESSION, EDITION, EPOCH))?;
    refused(
        "acknowledge after stopping",
        acknowledge(SESSION, &second, now + 9_000, BOOT),
        "reading_writer_expired",
    )?;
    held(
        "start again once stopped",
        R::start_writer(db, writer(OTHER_SESSION), start(0), now + 10_000, BOOT, EPOCH),
    )?;
    Ok(())
}

pub fn a_chapter_completes_only_once_it_is_read<D: Db, R: Position<D> + Evidence<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    refused(
        "complete an unread chapter",
        R::complete_chapter(db, READER, EDITION, FIRST, "page", NOW),
        "chapter_not_read",
    )?;
    refused(
        "complete in an unknown mode",
        R::complete_chapter(db, READER, EDITION, FIRST, "skimmed", NOW),
        "invalid_completion",
    )?;
    refused(
        "complete a missing section",
        R::complete_chapter(db, READER, EDITION, MISSING, "page", NOW),
        "invalid_anchor",
    )?;
    held(
        "save at the end",
        R::save(
            db,
            READER,
            EDITION,
            "operation-0000001",
            0,
            &place(SECOND, SECOND_LENGTH, None),
        ),
    )?;
    let reach = held("count", R::count_read_to_place(db, READER, EDITION))?;
    assert!(reach.done, "{reach:?}");
    let coverage = listed(held("chapters", R::completed_chapters(db, READER, EDITION))?);
    assert_eq!(
        coverage,
        [
            (FIRST.to_owned(), 0, "coverage".to_owned()),
            (SECOND.to_owned(), 0, "coverage".to_owned())
        ]
    );
    let completed = listed(held(
        "complete",
        R::complete_chapter(db, READER, EDITION, SECOND, "page", NOW),
    )?);
    assert_eq!(
        completed,
        [
            (FIRST.to_owned(), 0, "coverage".to_owned()),
            (SECOND.to_owned(), NOW, "page".to_owned())
        ]
    );
    let kept = listed(held(
        "complete again",
        R::complete_chapter(db, READER, EDITION, SECOND, "focus", NOW + 1),
    )?);
    assert_eq!(kept, completed);
    assert_eq!(
        held("another reader", R::completed_chapters(db, OTHER, EDITION))?,
        Vec::<CompletedChapter>::new()
    );
    Ok(())
}
