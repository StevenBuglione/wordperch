use rusqlite::{Connection, OptionalExtension};

use crate::error::{SchemaError, StoreError};
use crate::migration::{Migration, SchemaVersion, migrations};

#[derive(Debug)]
pub struct SchemaReport<'m> {
    pub version: Option<SchemaVersion>,
    pub applied: usize,
    pub pending: Vec<&'m Migration>,
}

impl SchemaReport<'_> {
    pub fn is_current(&self) -> bool {
        self.pending.is_empty()
    }
}

pub(crate) struct Row {
    version: Option<String>,
    description: String,
    kind: String,
    script: String,
    checksum: Option<i32>,
    success: bool,
}

pub(crate) fn verify(db: &Connection) -> Result<SchemaReport<'static>, StoreError> {
    check(&history(db)?.unwrap_or_default(), migrations())
}

pub(crate) fn openable(rows: &[Row], embedded: &[Migration]) -> Result<(), StoreError> {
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
    let applied = |m: &Migration| versions.iter().flatten().any(|version| *version == m.version);
    if let Some(newest) = versions.iter().flatten().max()
        && let Some(skipped) = embedded.iter().find(|m| m.version < *newest && !applied(m))
    {
        return Err(SchemaError::Skipped {
            version: skipped.version.clone(),
            script: skipped.script,
            newest: newest.clone(),
        }
        .into());
    }
    Ok(())
}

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

pub(crate) fn newest(rows: &[Row]) -> Result<Option<SchemaVersion>, StoreError> {
    Ok(versions(rows)?.into_iter().flatten().max())
}

fn versions(rows: &[Row]) -> Result<Vec<Option<SchemaVersion>>, StoreError> {
    let mut versions = Vec::with_capacity(rows.len());
    for row in rows {
        versions.push(row.version.as_deref().map(SchemaVersion::parse).transpose()?);
    }
    Ok(versions)
}

pub(crate) fn check<'m>(rows: &[Row], embedded: &'m [Migration]) -> Result<SchemaReport<'m>, StoreError> {
    openable(rows, embedded)?;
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

    Ok(SchemaReport {
        version: current.cloned(),
        applied: rows.len(),
        pending: embedded
            .iter()
            .filter(|m| current.is_none_or(|current| m.version > *current))
            .collect(),
    })
}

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
