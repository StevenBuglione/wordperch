mod audio;
pub(crate) mod files;
mod imports;
pub mod reader;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use tokio::sync::Semaphore;
use wordperch_plugins_api::folders::{Folder, MOST_FOLDERS, Overview};
use wordperch_store::{CachedReads as _, Error, Result, uuid};

use crate::manifest::FoldersSpec;
pub use imports::{Listing, Opened};
use reader::{AudioReader, Sandboxed};

const DRAWN_AT_ONCE: usize = 2;

pub struct Shared {
    root: PathBuf,
    reader: Arc<dyn AudioReader>,
    drawing: Semaphore,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared")
            .field("reader", &self.reader)
            .finish_non_exhaustive()
    }
}

impl Shared {
    pub fn new(root: PathBuf) -> Self {
        Self::reading_with(root, Arc::new(Sandboxed))
    }

    pub fn reading_with(root: PathBuf, reader: Arc<dyn AudioReader>) -> Self {
        Self {
            root,
            reader,
            drawing: Semaphore::new(DRAWN_AT_ONCE),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

pub(crate) struct Chosen {
    pub(crate) id: String,
    pub(crate) directory: String,
    pub(crate) asked_at: i64,
}

pub(crate) fn chosen(db: &Connection, plugin: &str) -> rusqlite::Result<Vec<Chosen>> {
    let mut query =
        db.prepare_cached("SELECT id, directory, asked_at FROM plugin_folder WHERE plugin_id=? ORDER BY added_at, id")?;
    let rows = query.query_map([plugin], |row| {
        Ok(Chosen {
            id: row.get(0)?,
            directory: row.get(1)?,
            asked_at: row.get(2)?,
        })
    })?;
    rows.collect()
}

pub(crate) fn directory(db: &Connection, plugin: &str, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT directory FROM plugin_folder WHERE plugin_id=? AND id=?",
        [plugin, id],
        |row| row.get(0),
    )
    .optional()
}

pub(crate) fn overview(db: &Connection, plugin: &str, spec: &FoldersSpec, root: &Path) -> Result<Overview> {
    let mut query = db.prepare_cached(
        "SELECT id, directory, ready, waiting, unreadable, looked_at, problem
         FROM plugin_folder WHERE plugin_id=? ORDER BY directory COLLATE NOCASE",
    )?;
    let folders = query.query_map([plugin], |row| {
        Ok(Folder {
            id: row.get(0)?,
            directory: row.get(1)?,
            ready: row.get(2)?,
            waiting: row.get(3)?,
            unreadable: row.get(4)?,
            looked_at: row.get(5)?,
            problem: row.get(6)?,
        })
    })?;
    let folders: Vec<Folder> = folders.collect::<rusqlite::Result<_>>()?;
    let directories = files::directories(root);
    let reachable = directories.is_some();
    let taken = |name: &String| {
        folders
            .iter()
            .any(|folder| folder.directory == *name || folder.directory.is_empty())
    };
    let available = directories.unwrap_or_default();
    let available = available.into_iter().filter(|name| !taken(name)).collect();
    Ok(Overview {
        label: spec.label.clone(),
        help: spec.help.clone(),
        folders,
        available,
        reachable,
    })
}

pub(crate) fn choose(tx: &Transaction<'_>, plugin: &str, root: &Path, directory: &str, now: i64) -> Result<()> {
    let already = chosen(tx, plugin)?;
    if already.iter().any(|other| other.directory == directory) {
        return Ok(());
    }
    if directory.contains('/') || files::folder(root, directory).is_none() {
        return Err(Error::Failure("plugin_folder_unavailable"));
    }
    let whole = directory.is_empty() || already.iter().any(|other| other.directory.is_empty());
    if !already.is_empty() && whole {
        return Err(Error::Failure("plugin_folder_overlaps"));
    }
    if already.len() >= MOST_FOLDERS {
        return Err(Error::Failure("too_many_plugin_folders"));
    }
    tx.execute(
        "INSERT INTO plugin_folder(id, plugin_id, directory, added_at, asked_at) VALUES(?1, ?2, ?3, ?4, ?4)",
        params![uuid()?, plugin, directory, now],
    )?;
    Ok(())
}

pub(crate) fn remove(tx: &Transaction<'_>, plugin: &str, id: &str) -> Result<bool> {
    let removed = tx.execute("DELETE FROM plugin_folder WHERE plugin_id=? AND id=?", [plugin, id])?;
    Ok(removed > 0)
}

pub(crate) fn look_again(tx: &Transaction<'_>, plugin: &str, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE plugin_folder SET asked_at=max(?, asked_at + 1) WHERE plugin_id=?",
        params![now, plugin],
    )?;
    Ok(())
}
