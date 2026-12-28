use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

pub mod adding;
pub mod audio;

use serde::{Deserialize, Serialize};
use std::path::Path;
use wordperch_core::db::Db;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(deny_unknown_fields)]
pub struct Identifier {
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    pub series: Option<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub isbn: Option<String>,
    pub cover: Option<String>,
    pub words: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Correction {
    pub title: String,
    pub authors: Vec<String>,
    pub series: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub path: String,
    pub digest: String,
    pub metadata: Metadata,
    pub corrected: bool,
    pub added_at: i64,
    pub changed_at: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub found: usize,
    pub indexed: usize,
    pub unchanged: usize,
    pub removed: usize,
    pub remaining: usize,
    pub refused: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    pub name: String,
    pub stamp: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub directory: String,
    pub writable: bool,
    pub connection: Option<String>,
    pub failure: Option<String>,
    pub scanned_at: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    pub root: &'a Path,
    pub originals: &'a Path,
    pub connection: &'a str,
}
pub const UPLOAD_LIMIT: usize = 128 * 1024 * 1024;

pub trait Folders<D: Db> {
    fn sections(db: &D::Conn) -> Result<Vec<LibrarySection>, D::Failure>;
    fn folders(db: &D::Conn, root: &Path) -> Result<Vec<Folder>, D::Failure>;
    fn connect(tx: &D::Tx<'_>, job: Job<'_>, directory: &str, writable: bool) -> Result<(), D::Failure>;
    fn adopt(tx: &D::Tx<'_>, connection: &str, state: &Path, folder: &Path) -> Result<usize, D::Failure>;
    fn scan(store: &D::Store, job: Job<'_>, budget: usize, now: i64) -> Result<Report, D::Failure>;
    fn list(db: &D::Conn, connection: &str) -> Result<Vec<Entry>, D::Failure>;
    fn correct(
        tx: &D::Tx<'_>,
        connection: &str,
        id: &str,
        edit: Option<&Correction>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn inbox(root: &Path) -> Result<Vec<Incoming>, D::Failure>;
    fn upload(root: &Path, name: &str, bytes: &[u8]) -> Result<(), D::Failure>;
    fn accept(db: &D::Conn, job: Job<'_>, name: &str, stamp: &str) -> Result<(), D::Failure>;
    fn content(db: &D::Conn, job: Job<'_>, id: &str, limit: u64) -> Result<std::fs::File, D::Failure>;
    fn cover(db: &D::Conn, job: Job<'_>, id: &str) -> Result<Option<(Vec<u8>, String)>, D::Failure>;
}

pub const NATIVE: &str = "native-folders";
use wordperch_library_provider_api::{BookListing, LibraryProvider, LibrarySection, SeriesListing};

#[derive(Debug, Clone)]
pub struct Files {
    pub root: std::path::PathBuf,
    pub originals: std::path::PathBuf,
}

impl Files {
    pub fn job<'a>(&'a self, connection: &'a str) -> Job<'a> {
        Job {
            root: &self.root,
            originals: &self.originals,
            connection,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shelved {
    pub section: String,
    pub series: Option<String>,
    pub listing: BookListing,
    pub revision: String,
    pub added_at: i64,
}

pub trait NativeProvider<D: Db>: LibraryProvider + Clone + 'static {
    fn open(
        db: &D::Conn,
        store: std::sync::Arc<D::Store>,
        files: Files,
        principal: &str,
        allowed: &[LibrarySection],
        recorded: Vec<Shelved>,
    ) -> Result<Self, D::Failure>;
    fn listings(&self) -> Vec<SeriesListing>;
    fn volumes(&self, series: &str) -> Vec<BookListing>;
}
