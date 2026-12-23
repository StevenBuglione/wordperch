use std::path::PathBuf;

use rusqlite::ErrorCode;

use crate::migration::SchemaVersion;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the database is busy: another writer held it past the busy timeout")]
    Busy(#[source] rusqlite::Error),
    #[error("could not open the database at {}", path.display())]
    Open {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("SQLite failed")]
    Sqlite(#[source] rusqlite::Error),
    #[error("could not create the backup at {}", path.display())]
    Backup {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Schema(#[from] SchemaError),
}

impl StoreError {
    pub fn is_busy(&self) -> bool {
        match self {
            Self::Busy(_) => true,
            Self::Open { source, .. } => {
                matches!(
                    source.sqlite_error_code(),
                    Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                )
            }
            Self::Sqlite(_) | Self::Backup { .. } | Self::Schema(_) => false,
        }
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

#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    #[error(
        "This database is at schema {found}, made by a newer WordPerch. This build reads schema {} at most. \
         Nothing was changed. Start the newer build, or restore a backup from before that upgrade together with \
         the build that made it.",
        known.as_ref().map_or_else(|| "none".to_owned(), ToString::to_string)
    )]
    Newer {
        found: SchemaVersion,
        known: Option<SchemaVersion>,
    },
    #[error(
        "Migration {version} ({script}) was applied with checksum {}, but this build's file has checksum {embedded}.",
        recorded.map_or_else(|| "none".to_owned(), |sum| sum.to_string())
    )]
    Checksum {
        version: SchemaVersion,
        script: &'static str,
        recorded: Option<i32>,
        embedded: i32,
    },
    #[error("Migration {version} was applied as \"{recorded}\", but this build calls it \"{embedded}\".")]
    Description {
        version: SchemaVersion,
        recorded: String,
        embedded: &'static str,
    },
    #[error("Migration {} ({script}) is of type {kind}, which this build does not apply.", version.as_deref().unwrap_or("without a version"))]
    Kind {
        version: Option<String>,
        script: String,
        kind: String,
    },
    #[error("Migration {version} ({script}) was applied, but this build does not carry it.")]
    Missing { version: SchemaVersion, script: String },
    #[error(
        "This database is at schema {newest} but never had migration {version} ({script}), which this build has. \
         Nothing was changed. Start the build that last opened this database, or restore a backup from before schema \
         {version}."
    )]
    Skipped {
        version: SchemaVersion,
        script: &'static str,
        newest: SchemaVersion,
    },
    #[error("Migration {version} ({script}) failed partway. Restore the copy from before the upgrade.")]
    Failed { version: SchemaVersion, script: String },
    #[error("The schema history has a row with version \"{0}\", which is not a Flyway version.")]
    Version(String),
}
