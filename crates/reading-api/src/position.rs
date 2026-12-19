use wordperch_core::db::Db;
use wordperch_core::reading::checkpoint::Checkpoint;
use wordperch_core::reading::checkpoint::CheckpointRequest;
use wordperch_core::reading::kavita;
use wordperch_core::reading::kavita::KavitaProgress;
use wordperch_core::reading::kavita::ProgressLocator;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Saved(Checkpoint),
    Stale(Option<Checkpoint>),
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCode {
    pub code: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPreview {
    pub source_generation: i32,
    pub href: String,
    pub offset: i32,
}

pub trait Position<D: Db> {
    fn checkpoint(db: &D::Conn, user: &str, edition: &str) -> Result<Option<Checkpoint>, D::Failure>;
    fn section_hrefs(db: &D::Conn, edition: &str) -> Result<Vec<String>, D::Failure>;
    fn book_of(db: &D::Conn, edition: &str) -> Result<Option<String>, D::Failure>;
    fn save(
        db: &D::Conn,
        user: &str,
        edition: &str,
        operation: &str,
        expected: i32,
        request: &CheckpointRequest,
    ) -> Result<Saved, D::Failure>;
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn save_tv(
        db: &D::Conn,
        user: &str,
        edition: &str,
        href: &str,
        offset: i32,
        expected_revision: Option<i32>,
        saved_by: Option<&str>,
    ) -> Result<(bool, Checkpoint), D::Failure>;
    fn opening(
        db: &D::Conn,
        user: &str,
        edition: &str,
        connection: &str,
        live: Option<&ProgressLocator>,
    ) -> Result<Option<Checkpoint>, D::Failure>;
    fn opening_place(
        db: &D::Conn,
        user: &str,
        edition: &str,
        connection: &str,
        live: Option<&ProgressLocator>,
    ) -> Result<Option<kavita::ReadPlace>, D::Failure>;
    fn kavita_progress(
        db: &D::Conn,
        user: &str,
        connection: &str,
        book: &str,
    ) -> Result<Option<KavitaProgress>, D::Failure>;
    fn export_recovery(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        code: &str,
        operation: &str,
        now: i64,
    ) -> Result<RecoveryCode, D::Failure>;
    fn preview_recovery(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        code: &str,
        now: i64,
    ) -> Result<RecoveryPreview, D::Failure>;
    fn restore_recovery(
        db: &D::Conn,
        reader: &str,
        edition: &str,
        code: &str,
        now: i64,
    ) -> Result<Checkpoint, D::Failure>;
}
