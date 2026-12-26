use workspace_hack as _;
mod adding;
mod audio;
mod files;
mod index;
mod metadata;
mod provider;
mod scan;
pub use provider::Provider;

use rusqlite::{Connection, Transaction};
use std::path::Path;
use wordperch_folders_api::{Correction, Entry, Folder, Incoming, Job, Report};
use wordperch_store::{Result, Sqlite, Store};

#[derive(Debug, Clone, Copy, Default)]
pub struct Folders;

impl wordperch_folders_api::Folders<Sqlite> for Folders {
    #[inline]
    fn sections(db: &Connection) -> Result<Vec<wordperch_library_provider_api::LibrarySection>> {
        index::sections(db)
    }
    #[inline]
    fn folders(db: &Connection, root: &Path) -> Result<Vec<Folder>> {
        index::folders(db, root)
    }
    #[inline]
    fn connect(tx: &Transaction<'_>, job: Job<'_>, directory: &str, writable: bool) -> Result<()> {
        index::connect(tx, job, directory, writable)
    }
    #[inline]
    fn adopt(tx: &Transaction<'_>, connection: &str, state: &Path, folder: &Path) -> Result<usize> {
        index::adopt(tx, connection, state, folder)
    }
    #[inline]
    fn scan(store: &Store, job: Job<'_>, budget: usize, now: i64) -> Result<Report> {
        scan::run(store, job, budget, now)
    }
    #[inline]
    fn list(db: &Connection, connection: &str) -> Result<Vec<Entry>> {
        index::list(db, connection)
    }
    #[inline]
    fn correct(tx: &Transaction<'_>, connection: &str, id: &str, edit: Option<&Correction>, now: i64) -> Result<()> {
        index::correct(tx, connection, id, edit, now)
    }
    #[inline]
    fn inbox(root: &Path) -> Result<Vec<Incoming>> {
        files::inbox(root)
    }
    #[inline]
    fn upload(root: &Path, name: &str, bytes: &[u8]) -> Result<()> {
        files::upload(root, name, bytes)
    }
    #[inline]
    fn accept(db: &Connection, job: Job<'_>, name: &str, stamp: &str) -> Result<()> {
        index::accept(db, job, name, stamp)
    }
    #[inline]
    fn content(db: &Connection, job: Job<'_>, id: &str, limit: u64) -> Result<std::fs::File> {
        index::content(db, job, id, limit)
    }
    #[inline]
    fn cover(db: &Connection, job: Job<'_>, id: &str) -> Result<Option<(Vec<u8>, String)>> {
        index::cover(db, job, id)
    }
}
