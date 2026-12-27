use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::export::publish;
use super::replay::{Replaced, Replaying, Wins};
use super::{Changes, ImportedWrites, WritesError, WritesFile, WritesSince, check};
use crate::store::Store;

pub fn import_writes(store: &Store, file: &Path) -> Result<ImportedWrites, WritesError> {
    let writes = read(file)?;
    store.write(|tx| {
        same_installation(tx, &writes)?;
        let (mut imported, replaced) = Replaying::new(tx, Wins::Newest).run(&writes.kinds)?;
        if !replaced.is_empty() {
            imported.replaced = Some(set_aside(file, &writes, replaced)?);
        }
        Ok(imported)
    })
}

pub(super) fn read(file: &Path) -> Result<WritesFile, WritesError> {
    let size = fs::symlink_metadata(file)
        .ok()
        .filter(fs::Metadata::is_file)
        .map(|m| m.len());
    check(
        size.is_some_and(|size| (1..=512_000_000).contains(&size)),
        "Name the writes file that export-since made.",
    )?;
    let writes: WritesFile = serde_json::from_str(&fs::read_to_string(file)?)?;
    check(
        writes.format == 1,
        format!("This build reads writes format 1, not {}.", writes.format),
    )?;
    Ok(writes)
}

pub(super) fn same_installation(db: &Connection, writes: &WritesFile) -> Result<(), WritesError> {
    check(
        super::query::single(db, "SELECT id FROM installation")? == writes.installation,
        "These writes come from another installation.",
    )
}

fn set_aside(file: &Path, writes: &WritesFile, replaced: Replaced) -> Result<PathBuf, WritesError> {
    let mut kinds: Vec<(&'static str, Changes)> = Vec::new();
    for (name, row) in replaced {
        match kinds.iter_mut().find(|(known, _)| *known == name) {
            Some((_, changes)) => changes.changed.push(row),
            None => kinds.push((
                name,
                Changes {
                    changed: vec![row],
                    removed: Vec::new(),
                },
            )),
        }
    }
    let set_aside = WritesSince {
        format: writes.format,
        installation: writes.installation.clone(),
        snapshot_schema: writes.snapshot_schema,
        source_schema: writes.source_schema,
        exported_at: writes.exported_at.clone(),
        kinds,
    };
    let target = (1..1000)
        .map(|number| file.with_extension(format!("replaced-{number}.json")))
        .find(|target| fs::symlink_metadata(target).is_err())
        .ok_or_else(|| WritesError::Check("Choose a new file for the writes.".to_owned()))?;
    publish(&target, &set_aside.to_text())?;
    Ok(target)
}
