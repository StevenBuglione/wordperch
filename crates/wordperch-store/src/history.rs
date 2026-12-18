//! Reads `flyway_schema_history` and checks it against a build's migrations, as Flyway validates before it migrates.

use rusqlite::{Connection, OptionalExtension};

use crate::error::{SchemaError, StoreError};
use crate::migration::{Migration, SchemaVersion, migrations};

/// What [`crate::Store::verify`] found: a history this build can serve.
#[derive(Debug)]
pub struct SchemaReport<'m> {
    /// The newest applied version, or `None` for a database Flyway never migrated.
    pub version: Option<SchemaVersion>,
    /// How many migrations the history records.
    pub applied: usize,
    /// The migrations this build carries that the database doesn't have yet, oldest first. [`crate::migrate`]
    /// applies them.
    pub pending: Vec<&'m Migration>,
}

impl SchemaReport<'_> {
    /// Whether the database has every migration this build carries.
    pub fn is_current(&self) -> bool {
        self.pending.is_empty()
    }
}

/// One row of the history, as Flyway wrote it.
pub(crate) struct Row {
    version: Option<String>,
    description: String,
    kind: String,
    script: String,
    checksum: Option<i32>,
    success: bool,
}

/// [`check`] on the database's history and the embedded migrations. A database without a history has every
/// migration pending. Reads only.
pub(crate) fn verify(db: &Connection) -> Result<SchemaReport<'static>, StoreError> {
    check(&history(db)?.unwrap_or_default(), migrations())
}

/// The Kotlin server's `requireKnownSchema`: refuses a history with a version newer than every migration of
/// `embedded` that this build doesn't carry ([`SchemaError::Newer`]), and nothing else.
pub(crate) fn newer(rows: &[Row], embedded: &[Migration]) -> Result<(), StoreError> {
    let versions = versions(rows)?;
    let known = embedded.iter().map(|m| &m.version).max();
    let carried = |version: &SchemaVersion| embedded.iter().any(|m| &m.version == version);
    if let Some(found) = versions
        .iter()
        .flatten()
        .filter(|version| !carried(version) && known.is_none_or(|known| *version > known))
        .max()
    {
        return Err(SchemaError::Newer {
            found: found.clone(),
            known: known.cloned(),
        }
        .into());
    }
    Ok(())
}

/// What Flyway's `info().pending()` lists before it validates: the migrations of `embedded` newer than every
/// version in the history, up to `target`.
pub(crate) fn pending<'m>(
    rows: &[Row],
    embedded: &'m [Migration],
    target: Option<&SchemaVersion>,
) -> Result<Vec<&'m Migration>, StoreError> {
    let versions = versions(rows)?;
    let latest = versions.iter().flatten().max();
    Ok(embedded
        .iter()
        .filter(|m| latest.is_none_or(|latest| m.version > *latest))
        .filter(|m| target.is_none_or(|target| m.version <= *target))
        .collect())
}

fn versions(rows: &[Row]) -> Result<Vec<Option<SchemaVersion>>, StoreError> {
    let mut versions = Vec::with_capacity(rows.len());
    for row in rows {
        versions.push(row.version.as_deref().map(SchemaVersion::parse).transpose()?);
    }
    Ok(versions)
}

/// Passes when every applied row matches a migration this build carries: same version, description, type and
/// checksum, and applied successfully. Refuses, in this order:
///
/// 1. a history with a version newer than every embedded migration, with the Kotlin server's `requireKnownSchema`
///    wording ([`SchemaError::Newer`]);
/// 2. a row that isn't a versioned SQL migration, failed partway, has no embedded migration, or whose description
///    or checksum differs;
/// 3. an embedded migration older than the newest applied one that was never applied.
///
/// Flyway's own validation refuses the same histories before it migrates, so neither server serves them. Flyway
/// would also accept rows of other types, such as a baseline, which no WordPerch build writes.
pub(crate) fn check<'m>(rows: &[Row], embedded: &'m [Migration]) -> Result<SchemaReport<'m>, StoreError> {
    newer(rows, embedded)?;
    let versions = versions(rows)?;
    let find = |version: &SchemaVersion| embedded.iter().find(|m| &m.version == version);

    let mut current: Option<&SchemaVersion> = None;
    for (row, version) in rows.iter().zip(&versions) {
        let Some(version) = version.as_ref().filter(|_| row.kind == "SQL") else {
            return Err(SchemaError::Kind {
                version: row.version.clone(),
                script: row.script.clone(),
                kind: row.kind.clone(),
            }
            .into());
        };
        if !row.success {
            return Err(SchemaError::Failed {
                version: version.clone(),
                script: row.script.clone(),
            }
            .into());
        }
        let Some(migration) = find(version) else {
            return Err(SchemaError::Missing {
                version: version.clone(),
                script: row.script.clone(),
            }
            .into());
        };
        if row.description != migration.description {
            return Err(SchemaError::Description {
                version: version.clone(),
                recorded: row.description.clone(),
                embedded: migration.description,
            }
            .into());
        }
        if row.checksum != Some(migration.checksum) {
            return Err(SchemaError::Checksum {
                version: version.clone(),
                script: migration.script,
                recorded: row.checksum,
                embedded: migration.checksum,
            }
            .into());
        }
        current = current.max(Some(version));
    }

    let applied = |m: &Migration| versions.iter().flatten().any(|version| *version == m.version);
    if let Some(skipped) = embedded
        .iter()
        .find(|m| current.is_some_and(|current| m.version < *current) && !applied(m))
    {
        return Err(SchemaError::Skipped {
            version: skipped.version.clone(),
            script: skipped.script,
        }
        .into());
    }
    Ok(SchemaReport {
        version: current.cloned(),
        applied: rows.len(),
        pending: embedded
            .iter()
            .filter(|m| current.is_none_or(|current| m.version > *current))
            .collect(),
    })
}

/// The history's rows in the order Flyway applied them, or `None` if the database has no history table.
pub(crate) fn history(db: &Connection) -> Result<Option<Vec<Row>>, StoreError> {
    let exists = db
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE type='table' AND name='flyway_schema_history'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !exists {
        return Ok(None);
    }
    let mut query = db.prepare(
        "SELECT version, description, type, script, checksum, success FROM flyway_schema_history ORDER BY installed_rank",
    )?;
    let rows = query
        .query_map([], |row| {
            Ok(Row {
                version: row.get(0)?,
                description: row.get(1)?,
                kind: row.get(2)?,
                script: row.get(3)?,
                checksum: row.get(4)?,
                success: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(rows))
}
