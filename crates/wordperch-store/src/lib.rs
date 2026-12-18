//! SQLite storage: the connection pool, transactions, the migration runner, backups, the schema lock and the reader
//! writes a rollback carries over ([`writes`]).
//!
//! The server keeps one SQLite database in WAL mode (see `docs/v2.0/platform/rust-server.md`).
//! [`Store`] opens it with fixed connection settings, reads on a small pool and writes on one connection with
//! `BEGIN IMMEDIATE`. [`migrate`] creates and migrates it first: it embeds the migration files, computes their CRC32
//! checksums, and records each in `flyway_schema_history`, the database's schema-history table, in that format's
//! exact rows (M10). [`Store::verify`] checks a database's history without writing anything.

mod error;
mod history;
mod migrate;
mod migration;
pub mod snapshot;
mod store;
pub mod writes;

use std::path::Path;

pub use error::{SchemaError, StoreError};
pub use history::SchemaReport;
pub use migrate::{Connected, Folders, MigrateError, Migrated, Migrator, SCHEMA_LOCK, migrate};
pub use migration::{Migration, SchemaVersion, checksum, migrations};
pub use rusqlite::{self, Connection, Transaction};
pub use store::{BUSY_TIMEOUT, DATABASE_FILE, Store, StoreOptions, UPGRADE_COPY};

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// Whether the last upgrade of the database in the `state` directory stopped partway. Its copy from before the
/// upgrade ([`UPGRADE_COPY`]) is still there, and the next [`migrate`] puts it
/// back and upgrades again. Don't serve from the database until then.
pub fn upgrade_interrupted(state: &Path) -> bool {
    state.join(UPGRADE_COPY).exists()
}
