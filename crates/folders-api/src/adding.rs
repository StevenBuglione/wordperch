use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;
use wordperch_core::db::Db;
use wordperch_library_provider_api::LibrarySection;

use crate::{Identifier, Metadata};

pub const FORMATS: [&str; 6] = ["epub", "fb2", "pdf", "cbz", "cbr", "cb7"];
pub const FILE_LIMIT: u64 = 512 * 1024 * 1024;
pub const PART_LIMIT: usize = 8 * 1024 * 1024;
pub const OPEN_LIMIT: usize = 100;
pub const SHARED_PROVIDER: &str = "added";
pub const PRIVATE_PROVIDER: &str = "added-private";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Everyone,
    Private,
}

impl Audience {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Private => "private",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Everyone, Self::Private].into_iter().find(|a| a.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Uploading,
    Checking,
    Added,
    AlreadyThere,
    Failed,
}

impl State {
    pub const ALL: [Self; 5] = [
        Self::Uploading,
        Self::Checking,
        Self::Added,
        Self::AlreadyThere,
        Self::Failed,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Uploading => "uploading",
            Self::Checking => "checking",
            Self::Added => "added",
            Self::AlreadyThere => "already_there",
            Self::Failed => "failed",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Unsupported,
    Protected,
    Damaged,
    ChapterTooLong,
    Empty,
    Changed,
    NoSpace,
    Server,
}

impl Reason {
    pub const ALL: [Self; 8] = [
        Self::Unsupported,
        Self::Protected,
        Self::Damaged,
        Self::ChapterTooLong,
        Self::Empty,
        Self::Changed,
        Self::NoSpace,
        Self::Server,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Protected => "protected",
            Self::Damaged => "damaged",
            Self::ChapterTooLong => "chapter_too_long",
            Self::Empty => "empty",
            Self::Changed => "changed",
            Self::NoSpace => "no_space",
            Self::Server => "server",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }

    pub const fn worth_a_retry(self) -> bool {
        matches!(self, Self::Changed | Self::NoSpace | Self::Server)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub id: String,
    pub key: String,
    pub name: String,
    pub bytes: u64,
    pub received: u64,
    pub state: State,
    pub reason: Option<Reason>,
    pub audience: Audience,
    pub created_at: i64,
    pub entry: Option<String>,
    pub book: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Places {
    pub originals: PathBuf,
    pub adding: PathBuf,
}

#[derive(Debug, Clone, Copy)]
pub struct At<'a> {
    pub places: &'a Places,
    pub reader: &'a str,
    pub now: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Announcement<'a> {
    pub key: &'a str,
    pub name: &'a str,
    pub bytes: u64,
    pub sha256: Option<&'a str>,
    pub audience: Audience,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum There {
    Entry(String),
    Book(String),
}

#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    pub from: u64,
    pub bytes: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File,
    Library,
    Person(Option<String>),
    Plugin { id: String, link: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub field: String,
    pub value: Value,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identified {
    pub kind: String,
    pub value: String,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details {
    pub identifiers: Vec<Identified>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub entry: String,
    pub audience: Audience,
    pub reader: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sought {
    pub metadata: Metadata,
    pub named_after_file: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookedUp {
    pub source: String,
    pub version: String,
    pub reference: String,
    pub link: Option<String>,
    pub fields: BTreeMap<String, Value>,
    pub identifiers: Vec<Identifier>,
    pub works: Vec<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forgotten {
    pub library: String,
    pub books: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Leaving<'a> {
    pub digest: &'a str,
    pub books: &'a [String],
    pub file: bool,
}

pub type Clear<'a, D> = dyn Fn(&<D as Db>::Conn, Leaving<'_>) -> Result<(), <D as Db>::Failure> + 'a;

#[derive(Debug, Clone, Copy)]
pub struct Edit<'a> {
    pub entry: &'a str,
    pub field: &'a str,
    pub value: &'a Value,
    pub by: &'a str,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    pub by: Option<String>,
    pub added_at: i64,
}

pub type Elsewhere<'a, D> = dyn Fn(&<D as Db>::Conn, &str) -> Result<Option<String>, <D as Db>::Failure> + 'a;

pub struct Check<'a, D: Db> {
    pub sections: &'a [String],
    pub elsewhere: &'a Elsewhere<'a, D>,
    pub library: &'a Library<'a, D>,
}

impl<D: Db> std::fmt::Debug for Check<'_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Check")
            .field("sections", &self.sections)
            .finish_non_exhaustive()
    }
}

pub type Library<'a, D> = dyn Fn(&<D as Db>::Conn, Audience) -> Result<String, <D as Db>::Failure> + 'a;

pub trait Adding<D: Db> {
    fn announce(
        db: &D::Conn,
        at: At<'_>,
        file: Announcement<'_>,
        there: Option<&There>,
        free: u64,
    ) -> Result<Added, D::Failure>;
    fn items(db: &D::Conn, at: At<'_>) -> Result<Vec<Added>, D::Failure>;
    fn item(db: &D::Conn, at: At<'_>, id: &str) -> Result<Added, D::Failure>;
    fn receive(store: &D::Store, at: At<'_>, id: &str, part: Part<'_>, free: u64) -> Result<Added, D::Failure>;
    fn waiting(db: &D::Conn) -> Result<Vec<(String, String)>, D::Failure>;
    fn check(store: &D::Store, at: At<'_>, id: &str, how: &Check<'_, D>) -> Result<Added, D::Failure>;
    fn give_up(db: &D::Conn, at: At<'_>, id: &str, reason: Reason) -> Result<(), D::Failure>;
    fn there(db: &D::Conn, sections: &[String], digest: &str) -> Result<Option<String>, D::Failure>;
    fn show_to(
        db: &D::Conn,
        at: At<'_>,
        id: &str,
        audience: Audience,
        library: &Library<'_, D>,
    ) -> Result<(), D::Failure>;
    fn remove(db: &D::Conn, at: At<'_>, id: &str) -> Result<(), D::Failure>;
    fn library(db: &D::Conn, owner: Option<&str>) -> Result<Option<String>, D::Failure>;
    fn open_library(db: &D::Conn, connection: &str, owner: Option<&str>) -> Result<(), D::Failure>;
    fn own_sections(db: &D::Conn, reader: &str) -> Result<Vec<LibrarySection>, D::Failure>;
    fn forget(db: &D::Conn, reader: &str, now: i64) -> Result<Option<Forgotten>, D::Failure>;
    fn kept(db: &D::Conn) -> Result<HashSet<String>, D::Failure>;
    fn tidy(store: &D::Store, places: &Places, now: i64, clear: &Clear<'_, D>) -> Result<usize, D::Failure>;
    fn details(db: &D::Conn, entry: &str) -> Result<Details, D::Failure>;
    fn metadata(db: &D::Conn, entry: &str) -> Result<Option<Metadata>, D::Failure>;
    fn edit(db: &D::Conn, edit: Edit<'_>) -> Result<(), D::Failure>;
    fn unfitted(db: &D::Conn, entry: &str) -> Result<Option<Metadata>, D::Failure>;
    fn fitted(db: &D::Conn, entry: &str, fields: &[(&str, Value)], now: i64) -> Result<bool, D::Failure>;
    fn sought(db: &D::Conn, entry: &str) -> Result<Option<Sought>, D::Failure>;
    fn looked_up(db: &D::Conn, entry: &str, found: &[LookedUp], now: i64) -> Result<bool, D::Failure>;
    fn listed(db: &D::Conn) -> Result<Vec<Listed>, D::Failure>;
    fn listed_since(db: &D::Conn, since: i64) -> Result<Vec<Listed>, D::Failure>;
    fn shared(db: &D::Conn, entry: &str) -> Result<Option<Shared>, D::Failure>;
    fn take_down(db: &D::Conn, entry: &str, now: i64) -> Result<(), D::Failure>;
    fn take_back(db: &D::Conn, entry: &str, field: &str, now: i64) -> Result<(), D::Failure>;
    fn free(places: &Path) -> Result<u64, D::Failure>;
    fn writer(name: &str) -> String;
}

#[cfg(test)]
mod tests;
