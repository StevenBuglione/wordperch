use wordperch_core::db::Db;
use wordperch_core::reading::ConfirmedRange;
use wordperch_core::reading::chapters::CompletedChapter;
use wordperch_core::reading::evidence::ReadingAck;
use wordperch_core::reading::evidence::ReadingBatch;
use wordperch_core::reading::reach::ConfirmedReach;
use wordperch_core::reading::reach::ReadingReach;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub epoch: String,
    pub expires_at: i64,
    pub offset: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct Start<'a> {
    pub href: &'a str,
    pub offset: i32,
    pub base_revision: i32,
}

pub trait Evidence<D: Db> {
    fn evidence_text(db: &D::Conn, edition: &str, href: &str) -> Result<String, D::Failure>;
    fn confirmed_reach(db: &D::Conn, user: &str, edition: &str) -> Result<ConfirmedReach, D::Failure>;
    fn reach(db: &D::Conn, user: &str, edition: &str) -> Result<ReadingReach, D::Failure>;
    fn ranges_in(db: &D::Conn, user: &str, edition: &str, href: &str) -> Result<Vec<ConfirmedRange>, D::Failure>;
    fn completed_chapters(db: &D::Conn, user: &str, edition: &str) -> Result<Vec<CompletedChapter>, D::Failure>;
    fn complete_chapter(
        db: &D::Conn,
        user: &str,
        edition: &str,
        href: &str,
        mode: &str,
        now: i64,
    ) -> Result<Vec<CompletedChapter>, D::Failure>;
    #[expect(
        clippy::too_many_arguments,
        reason = "the writer's own arguments, with the boot and the new epoch"
    )]
    fn start_writer(
        db: &D::Conn,
        user: &str,
        session: &[u8],
        edition: &str,
        start: Start<'_>,
        now_ms: i64,
        boot: &str,
        epoch: &str,
    ) -> Result<Lease, D::Failure>;
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn acknowledge(
        db: &D::Conn,
        user: &str,
        session: &[u8],
        edition: &str,
        batch: &ReadingBatch,
        now_ms: i64,
        boot: &str,
    ) -> Result<ReadingAck, D::Failure>;
    fn count_read_to_place(db: &D::Conn, user: &str, edition: &str) -> Result<ReadingReach, D::Failure>;
    fn stop_writer(db: &D::Conn, user: &str, session: &[u8], edition: &str, epoch: &str) -> Result<(), D::Failure>;
}
