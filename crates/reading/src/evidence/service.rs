use super::{
    CompletedChapter, ConfirmedRange, ConfirmedReach, Connection, Lease, ReadingAck, ReadingBatch, ReadingReach,
    Result, Start,
};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::evidence::Evidence<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn evidence_text(db: &Connection, edition: &str, href: &str) -> Result<String> {
        super::evidence_text(db, edition, href)
    }

    #[inline]
    fn confirmed_reach(db: &Connection, user: &str, edition: &str) -> Result<ConfirmedReach> {
        super::confirmed_reach(db, user, edition)
    }

    #[inline]
    fn reach(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
        super::reach(db, user, edition)
    }

    #[inline]
    fn ranges_in(db: &Connection, user: &str, edition: &str, href: &str) -> Result<Vec<ConfirmedRange>> {
        super::ranges_in(db, user, edition, href)
    }

    #[inline]
    fn completed_chapters(db: &Connection, user: &str, edition: &str) -> Result<Vec<CompletedChapter>> {
        super::completed_chapters(db, user, edition)
    }

    #[inline]
    fn complete_chapter(
        db: &Connection,
        user: &str,
        edition: &str,
        href: &str,
        mode: &str,
        now: i64,
    ) -> Result<Vec<CompletedChapter>> {
        super::complete_chapter::<L>(db, user, edition, href, mode, now)
    }

    #[inline]
    fn start_writer(
        db: &Connection,
        user: &str,
        session: &[u8],
        edition: &str,
        start: Start<'_>,
        now_ms: i64,
        boot: &str,
        epoch: &str,
    ) -> Result<Lease> {
        super::start_writer(db, user, session, edition, start, now_ms, boot, epoch)
    }

    #[inline]
    fn acknowledge(
        db: &Connection,
        user: &str,
        session: &[u8],
        edition: &str,
        batch: &ReadingBatch,
        now_ms: i64,
        boot: &str,
    ) -> Result<ReadingAck> {
        super::acknowledge(db, user, session, edition, batch, now_ms, boot)
    }

    #[inline]
    fn count_read_to_place(db: &Connection, user: &str, edition: &str) -> Result<ReadingReach> {
        super::count_read_to_place(db, user, edition)
    }

    #[inline]
    fn stop_writer(db: &Connection, user: &str, session: &[u8], edition: &str, epoch: &str) -> Result<()> {
        super::stop_writer(db, user, session, edition, epoch)
    }
}
