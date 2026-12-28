mod alone;
mod cached;
mod common;
pub mod compare;
mod error;
pub mod filing;
mod history;
mod look;
mod migrate;
mod migration;
mod patience;
pub mod replace;
mod sealed;
pub mod snapshot;
mod store;
pub mod writes;

use std::path::Path;

pub use alone::{Alone, SERVER_LOCK};
pub use cached::CachedReads;
pub use common::{Error, Result, Sqlite, column_bytes, now, now_millis, uuid};
pub use error::{SchemaError, StoreError};
pub use history::SchemaReport;
pub use look::{Look, look};
pub use migrate::{Connected, Folders, MigrateError, Migrated, Migrator, SCHEMA_LOCK, migrate};
pub use migration::{Migration, SchemaVersion, checksum, migrations};
pub use patience::block_until_free;
pub use rusqlite::{self, Connection, Transaction};
pub use sealed::{every_lock_opens, holds_sealed_data, sealed_columns};
pub use store::{BUSY_TIMEOUT, DATABASE_FILE, Store, StoreOptions, UPGRADE_COPY, at_one_moment};

use workspace_hack as _;

pub fn upgrade_interrupted(state: &Path) -> bool {
    state.join(UPGRADE_COPY).exists()
}
