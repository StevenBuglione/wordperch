use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

use std::path::PathBuf;

use wordperch_content::audiobook::Recording;
use wordperch_core::db::Db;
use wordperch_core::reading::checkpoint::Reading;
use wordperch_folders_api::audio::Audio;
use wordperch_folders_api::{Job, Shelved};
use wordperch_reading_api::music::{Choice, Chosen};
use wordperch_reading_api::recorded::{Recording as Kept, Restored};

pub type Told = Option<Vec<Option<Recording>>>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    pub found: usize,
    pub read: usize,
    pub remaining: usize,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ready,
    Protected,
    Unreadable,
}

impl State {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Protected => "protected",
            Self::Unreadable => "unreadable",
        }
    }

    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        [Self::Ready, Self::Protected, Self::Unreadable]
            .into_iter()
            .find(|state| state.word() == word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub part: u32,
    pub at_ms: i64,
    pub heard_ms: Option<i64>,
    pub revision: i32,
    pub saved_at: i64,
    pub saved_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub library: String,
    pub title: String,
    pub authors: Vec<String>,
    pub series: Option<String>,
    pub narrator: Option<String>,
    pub state: State,
    pub length_ms: Option<i64>,
    pub cover: bool,
    pub added_at: i64,
    pub place: Option<Place>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub format: String,
    pub bytes: i64,
    pub length_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: Option<String>,
    pub part: u32,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapters {
    pub version: String,
    pub revision: u32,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Correction<'a> {
    Title { chapter: u32, title: &'a str },
    Start { chapter: u32, start_ms: i64 },
    Remove { chapter: u32 },
    Undo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit<'a> {
    pub version: &'a str,
    pub revision: u32,
    pub correction: Correction<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Corrected {
    Done(Chapters),
    Changed,
    Refused,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audiobook {
    pub listed: Listed,
    pub about: Option<String>,
    pub language: Option<String>,
    pub year: Option<u32>,
    pub left_out: u32,
    pub version: String,
    pub parts: Vec<Part>,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub connection: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPart {
    pub file: Stored,
    pub stamp: String,
    pub format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub reader: &'a str,
    pub libraries: &'a [String],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard<'a> {
    Revision { expected: i32, operation: &'a str },
    Shown { expected: Option<i32> },
}

impl Guard<'_> {
    pub fn stood(self) -> bool {
        match self {
            Self::Revision { expected, .. } => expected > 0,
            Self::Shown { expected } => expected.is_some_and(|expected| expected > 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewPlace<'a> {
    pub version: &'a str,
    pub part: u32,
    pub at_ms: i64,
    pub device: Option<&'a str>,
    pub guard: Guard<'a>,
    pub reading: Reading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewMusic<'a> {
    pub choice: Option<Option<&'a Choice>>,
    pub chapters: Option<&'a [String]>,
    pub on: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Saved(Place),
    Stale(Option<Place>),
    Reused,
    OtherParts,
    NotFound,
}

pub trait Audiobooks<D: Db> {
    fn scan<F: Audio<D>>(
        store: &D::Store,
        job: Job<'_>,
        read: impl Fn(Vec<PathBuf>) -> Told,
        budget: usize,
        now: i64,
    ) -> Result<Report, D::Failure>;
    fn list(db: &D::Conn, asked: Asked<'_>, page: Page) -> Result<(Vec<Listed>, u32), D::Failure>;
    fn shelved(db: &D::Conn, libraries: &[String]) -> Result<Vec<Shelved>, D::Failure>;
    fn start_over(db: &D::Conn, reader: &str, audiobooks: &[String]) -> Result<(), D::Error>;
    fn began(db: &D::Conn, asked: Asked<'_>, id: &str) -> Result<i32, D::Failure>;
    fn begun_at(db: &D::Conn, reader: &str, audiobooks: &[String]) -> Result<Option<i64>, D::Error>;
    fn forget(db: &D::Conn, reader: &str, audiobooks: &[String]) -> Result<(), D::Error>;
    fn forget_library(db: &D::Conn, library: &str) -> Result<(), D::Error>;
    fn exported(db: &D::Conn, reader: &str) -> Result<Vec<Kept>, D::Failure>;
    fn restore(tx: &D::Tx<'_>, asked: Asked<'_>, kept: &[Kept], now: i64) -> Result<Restored, D::Failure>;
    fn is_one(db: &D::Conn, id: &str) -> Result<bool, D::Error>;
    fn audiobook(db: &D::Conn, asked: Asked<'_>, id: &str) -> Result<Option<Audiobook>, D::Failure>;
    fn chapters(db: &D::Conn, id: &str) -> Result<Option<Chapters>, D::Failure>;
    fn correct(tx: &D::Tx<'_>, id: &str, edit: Edit<'_>, now: i64) -> Result<Corrected, D::Failure>;
    fn part(db: &D::Conn, asked: Asked<'_>, id: &str, part: u32) -> Result<Option<StoredPart>, D::Failure>;
    fn cover(db: &D::Conn, asked: Asked<'_>, id: &str) -> Result<Option<Stored>, D::Failure>;
    fn music(db: &D::Conn, asked: Asked<'_>, id: &str) -> Result<Option<Chosen>, D::Failure>;
    fn choose_music(
        tx: &D::Tx<'_>,
        asked: Asked<'_>,
        id: &str,
        new: NewMusic<'_>,
        now: i64,
    ) -> Result<Option<Chosen>, D::Failure>;
    fn save(tx: &D::Tx<'_>, asked: Asked<'_>, id: &str, place: NewPlace<'_>, now: i64) -> Result<Saved, D::Failure>;
}
