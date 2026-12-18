//! SQLite storage: the connection pool, transactions, the Flyway-compatible migration runner, backups, the schema lock
//! and the reader writes a rollback carries over ([`writes`]).
//!
//! The server keeps one SQLite database in WAL mode, which the archived Kotlin server can still open for a rollback
//! (see `docs/v2.0/platform/rust-server.md`).
//! [`Store`] opens it with the Kotlin store's settings, reads on a small pool and writes on one connection with
//! `BEGIN IMMEDIATE`. [`migrate`] creates and migrates it first, as the Kotlin store's start did: it embeds the same
//! migration files, computes Flyway's checksums for them, and writes `flyway_schema_history` exactly as Flyway 13
//! does, so the Kotlin server's Flyway validates a database Rust migrated (M10). [`Store::verify`] checks a
//! database's history without writing anything.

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
/// upgrade ([`UPGRADE_COPY`]) is still there, and the next [`migrate`] (or the archived Kotlin server's start) puts it
/// back and upgrades again. Don't serve from the database until then.
pub fn upgrade_interrupted(state: &Path) -> bool {
    state.join(UPGRADE_COPY).exists()
}
