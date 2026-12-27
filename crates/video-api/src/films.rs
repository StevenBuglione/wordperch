use wordperch_core::db::Db;

use crate::{File, FilePlace, Kind, PictureKind, Relation, Subtitles, Viewer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub at_ms: u64,
    pub duration_ms: Option<u64>,
    pub going: bool,
    pub finished: bool,
    pub changed_at: i64,
    pub said_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Within {
    pub series: String,
    pub title: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub work: String,
    pub kind: Kind,
    pub title: String,
    pub year: Option<u16>,
    pub duration_ms: Option<u64>,
    pub pictures: Vec<(PictureKind, String)>,
    pub place: Option<Place>,
    pub within: Option<Within>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Title,
    Added,
}

#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    pub kind: Option<Kind>,
    pub order: Order,
    pub words: Option<&'a str>,
    pub after: Option<&'a str>,
    pub most: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    pub cards: Vec<Card>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub start_ms: u64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contents {
    pub duration_ms: Option<u64>,
    pub picture: Option<String>,
    pub width: u32,
    pub height: u32,
    pub sounds: Vec<String>,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playable {
    pub source: String,
    pub item: String,
    pub file: File,
    pub contents: Contents,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Season {
    pub work: String,
    pub number: Option<u32>,
    pub title: String,
    pub episodes: Vec<Card>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub card: Card,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub trailer: bool,
    pub playable: Option<Playable>,
    pub books: Vec<(String, Relation)>,
    pub seasons: Vec<Season>,
    pub next: Option<String>,
    pub off_tv: bool,
}

pub trait Films<D: Db> {
    fn there_are(db: &D::Conn, viewer: Viewer<'_>, kind: Kind) -> Result<bool, D::Failure>;
    fn shelf(db: &D::Conn, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Shelf, D::Failure>;
    fn card(db: &D::Conn, viewer: Viewer<'_>, work: &str) -> Result<Option<Card>, D::Failure>;
    fn about(db: &D::Conn, viewer: Viewer<'_>, work: &str) -> Result<Option<About>, D::Failure>;
    fn playable(db: &D::Conn, viewer: Viewer<'_>, work: &str) -> Result<Option<Playable>, D::Failure>;
    fn subtitles(db: &D::Conn, source: &str, item: &str, version: &str) -> Result<Vec<Subtitles>, D::Failure>;
    fn picture(
        db: &D::Conn,
        viewer: Viewer<'_>,
        work: &str,
        kind: PictureKind,
    ) -> Result<Option<(String, FilePlace)>, D::Failure>;
    fn unread(db: &D::Conn, source: &str, most: u32) -> Result<Vec<(String, File)>, D::Failure>;
    fn read(tx: &D::Tx<'_>, source: &str, item: &str, file: &File, contents: &Contents) -> Result<(), D::Failure>;
}
