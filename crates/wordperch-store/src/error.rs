//! The store's errors.

use std::path::PathBuf;

use rusqlite::ErrorCode;

use crate::migration::SchemaVersion;

/// Why a store call failed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Another connection, usually the Kotlin server's, held the write lock past the busy timeout. The HTTP layer
    /// answers `storage_unavailable`, as Kotlin does for any SQL failure.
    #[error("the database is busy: another writer held it past the busy timeout")]
    Busy(#[source] rusqlite::Error),
    /// The database could not be opened.
    #[error("could not open the database at {}", path.display())]
    Open {
        /// The database file.
        path: PathBuf,
        /// What SQLite reported.
        #[source]
        source: rusqlite::Error,
    },
    /// Any other SQLite failure.
    #[error("SQLite failed")]
    Sqlite(#[source] rusqlite::Error),
    /// The backup destination could not be created.
    #[error("could not create the backup at {}", path.display())]
    Backup {
        /// The backup file.
        path: PathBuf,
        /// What the file system reported.
        #[source]
        source: std::io::Error,
    },
    /// The database's migration history does not match the migrations this build carries.
    #[error(transparent)]
    Schema(#[from] SchemaError),
}

impl StoreError {
    /// Whether the failure was a lock held too long by another connection, as opposed to a broken database.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Busy(_))
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy(error),
            _ => Self::Sqlite(error),
        }
    }
}

/// How a database's `flyway_schema_history` disagrees with the embedded migrations. Each is a database this build
/// must not serve. Flyway refuses the same databases when it validates before migrating.
#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    /// A newer build migrated this database. Mirrors the Kotlin server's `requireKnownSchema`.
    #[error(
        "This database is at schema {found}, made by a newer WordPerch. This build reads schema {} at most. \
         Nothing was changed. Start the newer build, or restore a backup from before that upgrade together with \
         the build that made it.",
        known.as_ref().map_or_else(|| "none".to_owned(), ToString::to_string)
    )]
    Newer {
        /// The newest version in the history.
        found: SchemaVersion,
        /// The newest version this build carries.
        known: Option<SchemaVersion>,
    },
    /// The file a migration was applied from has changed since.
    #[error(
        "Migration {version} ({script}) was applied with checksum {}, but this build's file has checksum {embedded}.",
        recorded.map_or_else(|| "none".to_owned(), |sum| sum.to_string())
    )]
    Checksum {
        /// The migration's version.
        version: SchemaVersion,
        /// The script this build carries for it.
        script: &'static str,
        /// The checksum in the history.
        recorded: Option<i32>,
        /// The checksum of this build's file.
        embedded: i32,
    },
    /// A migration was applied under another description.
    #[error("Migration {version} was applied as \"{recorded}\", but this build calls it \"{embedded}\".")]
    Description {
        /// The migration's version.
        version: SchemaVersion,
        /// The description in the history.
        recorded: String,
        /// The description this build derives from the file name.
        embedded: &'static str,
    },
    /// A history row is of a kind this build never writes: not a versioned SQL migration.
    #[error("Migration {} ({script}) is of type {kind}, which this build does not apply.", version.as_deref().unwrap_or("without a version"))]
    Kind {
        /// The row's version, if it has one.
        version: Option<String>,
        /// The row's script.
        script: String,
        /// The row's type.
        kind: String,
    },
    /// A migration older than this build's newest was applied but this build does not carry it.
    #[error("Migration {version} ({script}) was applied, but this build does not carry it.")]
    Missing {
        /// The migration's version.
        version: SchemaVersion,
        /// The script in the history.
        script: String,
    },
    /// A migration this build carries was skipped: a later one was applied without it.
    #[error("Migration {version} ({script}) was never applied, but later migrations were.")]
    Skipped {
        /// The migration's version.
        version: SchemaVersion,
        /// The script this build carries.
        script: &'static str,
    },
    /// A migration failed partway, which Flyway records for a migration that ran outside a transaction.
    #[error("Migration {version} ({script}) failed partway. Restore the copy from before the upgrade.")]
    Failed {
        /// The migration's version.
        version: SchemaVersion,
        /// The script in the history.
        script: String,
    },
    /// A history row's version is not a Flyway version.
    #[error("The schema history has a row with version \"{0}\", which is not a Flyway version.")]
    Version(String),
}
