use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use wordperch_core::db::Db;

use crate::Source;

pub const MOST_FOLDERS: usize = 20;
pub const HELD_FOR: i64 = 12 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: String,
    pub directory: String,
    pub tracks: u32,
    pub playlists: u32,
    pub unplayable: u32,
    pub waiting: u32,
    pub skipped: u32,
    pub scanned_at: Option<i64>,
    pub failure: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview {
    pub folders: Vec<Folder>,
    pub available: Vec<String>,
    pub reachable: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    pub found: usize,
    pub read: usize,
    pub unplayable: usize,
    pub remaining: usize,
}

pub trait Folders<D: Db> {
    fn overview(db: &D::Conn, root: &Path) -> Result<Overview, D::Failure>;
    fn choose(tx: &D::Tx<'_>, root: &Path, directory: &str, now: i64) -> Result<String, D::Failure>;
    fn remove(tx: &D::Tx<'_>, id: &str) -> Result<bool, D::Failure>;
    fn scan(store: &D::Store, root: &Path, budget: Duration, now: i64) -> Result<Report, D::Failure>;
    fn source(store: Arc<D::Store>, root: PathBuf) -> Arc<dyn Source>;
}

pub trait Access<D: Db> {
    fn allowed(db: &D::Conn, reader: &str, source: &str) -> Result<bool, D::Failure>;
    fn listeners(db: &D::Conn, source: &str) -> Result<Vec<String>, D::Failure>;
    fn allow(tx: &D::Tx<'_>, source: &str, readers: &[String], now: i64) -> Result<(), D::Failure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub lost: bool,
}

pub trait Places<D: Db> {
    fn chosen(db: &D::Conn, reader: &str, source: &str) -> Result<Option<Place>, D::Failure>;
    fn taken(db: &D::Conn, reader: &str, source: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn choose(tx: &D::Tx<'_>, reader: &str, source: &str, place: &Place, now: i64) -> Result<bool, D::Failure>;
    fn used(tx: &D::Tx<'_>, reader: &str, source: &str, now: i64) -> Result<(), D::Failure>;
    fn lost(tx: &D::Tx<'_>, reader: &str, source: &str, now: i64) -> Result<(), D::Failure>;
    fn leave(tx: &D::Tx<'_>, reader: &str, source: &str) -> Result<(), D::Failure>;
}
