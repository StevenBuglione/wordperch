mod access;
mod files;
mod index;
mod playlist;
mod reader;
mod scan;
mod source;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, Transaction};
use wordperch_music_api::{Overview, Place, Report, Source};
use wordperch_store::{Result, Sqlite, Store};

use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Music;

impl wordperch_music_api::Folders<Sqlite> for Music {
    #[inline]
    fn overview(db: &Connection, root: &Path) -> Result<Overview> {
        index::overview(db, root)
    }
    #[inline]
    fn choose(tx: &Transaction<'_>, root: &Path, directory: &str, now: i64) -> Result<String> {
        index::choose(tx, root, directory, now)
    }
    #[inline]
    fn remove(tx: &Transaction<'_>, id: &str) -> Result<bool> {
        index::remove(tx, id)
    }
    #[inline]
    fn scan(store: &Store, root: &Path, budget: Duration, now: i64) -> Result<Report> {
        scan::run(store, &reader::Sandboxed, root, budget, now)
    }
    #[inline]
    fn source(store: Arc<Store>, root: PathBuf) -> Arc<dyn Source> {
        Arc::new(source::OwnMusic::new(store, root, Arc::new(reader::Sandboxed)))
    }
}

impl wordperch_music_api::Access<Sqlite> for Music {
    #[inline]
    fn allowed(db: &Connection, reader: &str, source: &str) -> Result<bool> {
        access::allowed(db, reader, source)
    }
    #[inline]
    fn listeners(db: &Connection, source: &str) -> Result<Vec<String>> {
        access::listeners(db, source)
    }
    #[inline]
    fn allow(tx: &Transaction<'_>, source: &str, readers: &[String], now: i64) -> Result<()> {
        access::allow(tx, source, readers, now)
    }
}

impl wordperch_music_api::Places<Sqlite> for Music {
    #[inline]
    fn chosen(db: &Connection, reader: &str, source: &str) -> Result<Option<Place>> {
        access::chosen(db, reader, source)
    }
    #[inline]
    fn taken(db: &Connection, reader: &str, source: &str, now: i64) -> Result<Vec<String>> {
        access::taken(db, reader, source, now)
    }
    #[inline]
    fn choose(tx: &Transaction<'_>, reader: &str, source: &str, place: &Place, now: i64) -> Result<bool> {
        access::choose(tx, reader, source, place, now)
    }
    #[inline]
    fn used(tx: &Transaction<'_>, reader: &str, source: &str, now: i64) -> Result<()> {
        access::used(tx, reader, source, now)
    }
    #[inline]
    fn lost(tx: &Transaction<'_>, reader: &str, source: &str, now: i64) -> Result<()> {
        access::lost(tx, reader, source, now)
    }
    #[inline]
    fn leave(tx: &Transaction<'_>, reader: &str, source: &str) -> Result<()> {
        access::leave(tx, reader, source)
    }
}
