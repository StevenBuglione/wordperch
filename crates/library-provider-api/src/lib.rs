mod provider;

pub use provider::{
    BookRef, Call, Capability, CatalogChange, CatalogPage, ChangePage, ContentReceipt, ContentSink, Cover,
    LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider, PageRequest, Part, Placed,
    ProgressLocator, ReadingList, ReadingListItem, SeriesFilter, SeriesMetadata, SeriesPage, SeriesRef, Span,
};
use workspace_hack as _;

pub const RECORDED: &str = ".audiobook";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgeLimit {
    pub rating: i32,
    pub include_unrated: bool,
}

impl AgeLimit {
    pub fn allows(self, rating: i64) -> bool {
        if rating <= 0 {
            self.include_unrated
        } else {
            rating <= i64::from(self.rating)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedAccount {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub can_download: bool,
    pub age_limit: Option<AgeLimit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySection {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeriesListing {
    pub id: String,
    pub section: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub created_at: String,
    pub revision: String,
    pub word_count: i64,
    pub pages: i32,
    pub pages_read: i32,
    pub last_read_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonDetail {
    pub id: String,
    pub biography: Option<String>,
    pub has_portrait: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookListing {
    pub id: String,
    pub number: Option<f64>,
    pub volume_name: Option<String>,
    pub title: Option<String>,
    pub title_name: Option<String>,
    pub range: Option<String>,
    pub special: bool,
    pub pages: i32,
    pub pages_read: i32,
    pub last_read_at: Option<String>,
    pub summary: Option<String>,
    pub writers: Vec<Person>,
    pub genres: Vec<String>,
    pub age_rating: i32,
    pub release_date: Option<String>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    pub word_count: i64,
    pub formats: Vec<String>,
    pub created_at: Option<String>,
    pub tags: Vec<String>,
}

impl BookListing {
    pub fn recorded(&self) -> bool {
        self.formats.iter().any(|format| format == RECORDED)
    }
}
