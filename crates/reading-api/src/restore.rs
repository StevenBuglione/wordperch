use crate::archive::FORMAT;
use crate::music::Kind;
use crate::recorded::Recording;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::collections::HashSet;
use wordperch_core::db::Db;
use wordperch_core::utf16;
use wordperch_library_api::shelves;

pub fn format() -> String {
    FORMAT.to_owned()
}

pub const fn first_version() -> i32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    #[serde(default = "format")]
    pub format: String,
    #[serde(default = "first_version")]
    pub version: i32,
    #[serde(default)]
    pub exported_at: i64,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub places: Vec<Place>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub ratings: Vec<Rating>,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub reading_time: Vec<ReadingTime>,
    #[serde(default)]
    pub finishes: Vec<Finish>,
    #[serde(default)]
    pub goals: Option<Goals>,
    #[serde(default)]
    pub shelves: Vec<Shelf>,
    #[serde(default)]
    pub music: Vec<Music>,
    #[serde(default)]
    pub recordings: Vec<Recording>,
    #[serde(default)]
    pub notebook: Option<serde_json::Value>,
    #[serde(default)]
    pub helpers: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Music {
    pub book_id: String,
    pub title: String,
    #[serde(default)]
    pub href: String,
    pub kind: Kind,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub item_title: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub anchor: Anchor,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub anchor: Anchor,
    pub excerpt: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub anchor: Anchor,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub book_id: String,
    pub title: String,
    pub mark: String,
    pub at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub book_id: String,
    pub title: String,
    pub rating: String,
    pub at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub completed_at: i64,
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingTime {
    pub book_id: String,
    pub title: String,
    pub hour: i64,
    pub millis: i64,
    pub words: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finish {
    pub book_id: String,
    pub title: String,
    pub at: i64,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    #[serde(default)]
    pub books_per_year: Option<i32>,
    #[serde(default)]
    pub minutes_per_day: Option<i32>,
}

pub fn added() -> String {
    "added".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Shelf {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "rules")]
    pub rules: Option<shelves::Rules>,
    #[serde(default = "added")]
    pub sort: String,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub home: bool,
    #[serde(default)]
    pub books: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRules {
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub series: Vec<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub states: Vec<String>,
    #[serde(default)]
    pub ratings: Vec<String>,
    #[serde(default)]
    pub added_within_days: Option<i32>,
    #[serde(default)]
    pub min_hours: Option<shelves::JavaDouble>,
    #[serde(default)]
    pub max_hours: Option<shelves::JavaDouble>,
    #[serde(default)]
    pub libraries: Vec<String>,
}

pub fn rules<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<shelves::Rules>, D::Error> {
    Ok(
        Option::<ArchiveRules>::deserialize(deserializer)?.map(|r| shelves::Rules {
            authors: r.authors,
            series: r.series,
            genres: r.genres,
            formats: r.formats,
            states: r.states,
            ratings: r.ratings,
            added_within_days: r.added_within_days,
            min_hours: r.min_hours,
            max_hours: r.max_hours,
            libraries: r.libraries,
        }),
    )
}

#[derive(Debug)]
pub enum Unpacked {
    Text(String),
    Missing,
    Thrown(Option<String>),
}

impl Incoming {
    pub fn with_places(&self) -> Vec<String> {
        let ids = self.notes.iter().map(|n| &n.anchor.book_id);
        let ids = ids.chain(self.bookmarks.iter().map(|b| &b.anchor.book_id));
        let ids = ids.chain(self.places.iter().map(|p| &p.anchor.book_id));
        let ids = ids.chain(self.music.iter().filter(|m| !m.href.is_empty()).map(|m| &m.book_id));
        distinct(ids.chain(self.chapters.iter().map(|c| &c.book_id)))
    }

    pub fn books(&self) -> Vec<String> {
        let placed = self.with_places();
        let others = self.marks.iter().map(|m| &m.book_id);
        let others = others.chain(self.ratings.iter().map(|r| &r.book_id));
        let others = others.chain(self.music.iter().map(|m| &m.book_id));
        let others = others.chain(self.reading_time.iter().map(|t| &t.book_id));
        let all = distinct(
            placed
                .iter()
                .chain(others.chain(self.finishes.iter().map(|f| &f.book_id))),
        );
        all.into_iter()
            .filter(|id| (1..=64).contains(&utf16::utf16_len(id)))
            .take(500)
            .collect()
    }
}

pub fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(id.as_str())).cloned().collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub notes: i32,
    pub bookmarks: i32,
    pub places: i32,
    pub marks: i32,
    pub ratings: i32,
    pub chapters: i32,
    pub reading_time: i32,
    pub finishes: i32,
    pub goals: i32,
    pub shelves: i32,
    pub music: i32,
    pub pages: i32,
    pub helpers: i32,
    pub already_here: i32,
    pub missing_books: Vec<String>,
    pub unplaced: Vec<String>,
}

#[derive(Debug)]
pub struct Here<'a> {
    pub visible: &'a HashSet<String>,
    pub editions: &'a HashMap<String, (String, String)>,
}

pub trait Restore<D: Db> {
    fn unpack(upload: &[u8]) -> Unpacked;
    fn parse(text: &str) -> Result<Incoming, D::Failure>;
    fn restore(
        db: &D::Conn,
        principal: &str,
        archive: &Incoming,
        here: &Here<'_>,
        now: i64,
    ) -> Result<Report, D::Failure>;
}
