use super::{
    Checkpoint, CheckpointRequest, Connection, KavitaProgress, ProgressLocator, RecoveryCode, RecoveryPreview, Result,
    Saved, kavita,
};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::position::Position<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn checkpoint(db: &Connection, user: &str, edition: &str) -> Result<Option<Checkpoint>> {
        super::checkpoint(db, user, edition)
    }

    #[inline]
    fn section_hrefs(db: &Connection, edition: &str) -> Result<Vec<String>> {
        super::section_hrefs(db, edition)
    }

    #[inline]
    fn book_of(db: &Connection, edition: &str) -> Result<Option<String>> {
        super::book_of(db, edition)
    }

    #[inline]
    fn save(
        db: &Connection,
        user: &str,
        edition: &str,
        operation: &str,
        expected: i32,
        request: &CheckpointRequest,
    ) -> Result<Saved> {
        super::save(db, user, edition, operation, expected, request)
    }

    #[inline]
    fn save_tv(
        db: &Connection,
        user: &str,
        edition: &str,
        href: &str,
        offset: i32,
        expected_revision: Option<i32>,
        saved_by: Option<&str>,
    ) -> Result<(bool, Checkpoint)> {
        super::save_tv(db, user, edition, href, offset, expected_revision, saved_by)
    }

    #[inline]
    fn opening(
        db: &Connection,
        user: &str,
        edition: &str,
        connection: &str,
        live: Option<&ProgressLocator>,
    ) -> Result<Option<Checkpoint>> {
        super::opening::<L>(db, user, edition, connection, live)
    }

    #[inline]
    fn opening_place(
        db: &Connection,
        user: &str,
        edition: &str,
        connection: &str,
        live: Option<&ProgressLocator>,
    ) -> Result<Option<kavita::ReadPlace>> {
        super::opening_place::<L>(db, user, edition, connection, live)
    }

    #[inline]
    fn kavita_progress(db: &Connection, user: &str, connection: &str, book: &str) -> Result<Option<KavitaProgress>> {
        super::kavita_progress::<L>(db, user, connection, book)
    }

    #[inline]
    fn export_recovery(
        db: &Connection,
        reader: &str,
        edition: &str,
        code: &str,
        operation: &str,
        now: i64,
    ) -> Result<RecoveryCode> {
        super::export_recovery(db, reader, edition, code, operation, now)
    }

    #[inline]
    fn preview_recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<RecoveryPreview> {
        super::preview_recovery(db, reader, edition, code, now)
    }

    #[inline]
    fn restore_recovery(db: &Connection, reader: &str, edition: &str, code: &str, now: i64) -> Result<Checkpoint> {
        super::restore_recovery(db, reader, edition, code, now)
    }
}
