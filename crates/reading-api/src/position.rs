use wordperch_core::db::Db;
use wordperch_core::reading::checkpoint::Checkpoint;
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::LivePlace;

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

#[derive(Debug, Clone, Copy)]
pub struct TvSave<'a> {
    pub href: &'a str,
    pub offset: i32,
    pub expected_revision: Option<i32>,
    pub saved_by: Option<&'a str>,
    pub reading: Reading,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    pub reader: String,
    pub book: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryOffer {
    pub library: String,
    pub href: String,
    pub offset: i32,
    pub percent: i32,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub place: Checkpoint,
    pub estimate: bool,
    pub library: Option<LibraryOffer>,
}

pub trait Position<D: Db> {
    fn stopped(db: &D::Conn, since: i64, quiet_from: i64) -> Result<Vec<Stopped>, D::Failure>;
    fn checkpoint(db: &D::Conn, user: &str, edition: &str) -> Result<Option<Checkpoint>, D::Failure>;
    fn began(db: &D::Conn, user: &str, edition: &str) -> Result<i32, D::Failure>;
    fn section_hrefs(db: &D::Conn, edition: &str) -> Result<Vec<String>, D::Failure>;
    fn book_of(db: &D::Conn, edition: &str) -> Result<Option<String>, D::Failure>;
    fn read_editions(db: &D::Conn, user: &str, book: &str) -> Result<Vec<String>, D::Failure>;
    fn save(
        db: &D::Conn,
        user: &str,
        edition: &str,
        operation: &str,
        expected: i32,
        request: &CheckpointRequest,
    ) -> Result<Saved, D::Failure>;
    fn save_tv(db: &D::Conn, user: &str, edition: &str, save: TvSave<'_>) -> Result<(bool, Checkpoint), D::Failure>;
    fn opening(
        db: &D::Conn,
        user: &str,
        edition: &str,
        live: Option<LivePlace<'_>>,
        within: Option<&View>,
    ) -> Result<Option<Opening>, D::Failure>;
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
