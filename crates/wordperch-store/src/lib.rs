//! SQLite storage: the connection pool, transactions, the Flyway-compatible migration runner, backups and the schema lock.
//!
//! The Rust and Kotlin servers share one SQLite database in WAL mode (see `docs/v2.0/platform/rust-server.md`).
//! [`Store`] opens it with the Kotlin store's settings, reads on a small pool and writes on one connection with
//! `BEGIN IMMEDIATE`. Until the switchover (M10) the Kotlin server alone migrates the schema: this crate embeds the
//! same migration files, computes Flyway's checksums for them, and [`Store::verify`] checks a database's
//! `flyway_schema_history` against them without writing anything.

mod error;
mod history;
mod migration;
pub mod snapshot;
mod store;

use std::path::Path;

pub use error::{SchemaError, StoreError};
pub use history::SchemaReport;
pub use migration::{Migration, SchemaVersion, checksum, migrations};
pub use rusqlite::{self, Connection, Transaction};
pub use store::{BUSY_TIMEOUT, DATABASE_FILE, Store, StoreOptions, UPGRADE_COPY};

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// Whether the Kotlin server's last upgrade of the database in the `state` directory stopped partway. Its copy from
/// before the upgrade ([`UPGRADE_COPY`]) is still there, and the next Kotlin start puts it back and upgrades again.
/// Don't serve from the database until then.
pub fn upgrade_interrupted(state: &Path) -> bool {
    state.join(UPGRADE_COPY).exists()
}
