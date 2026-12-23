use workspace_hack as _;

use rusqlite::Connection;
use wordperch_store::Sqlite;

#[derive(Debug, Clone, Copy, Default)]
pub struct BackupStorage;

impl wordperch_backup_storage_api::BackupStorage<Sqlite> for BackupStorage {
    #[inline]
    fn ready(db: &Connection) -> rusqlite::Result<bool> {
        db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .map(|one| one == 1)
    }
}
