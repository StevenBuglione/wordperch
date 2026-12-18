//! The library contract's shapes (Kotlin `plugins/api/.../library`): what a library provider such as Kavita tells
//! the server about an account, its sections, its series and their books. The provider fills them; the catalogue
//! sync stores them.
//!
//! [`LibraryProvider`] is the contract itself; its contract kit is `wordperch_testkit::library`.
//!
//! A provider names everything with opaque text (Kavita's integers as their decimal strings), and nothing here does
//! arithmetic on an ID.

mod provider;

pub use provider::{
    BookRef, Call, Capability, CatalogChange, CatalogPage, ChangePage, ContentReceipt, ContentSink, Cover,
    LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider, PageRequest, ProgressLocator, ReadingList,
    ReadingListItem, SeriesFilter, SeriesMetadata, SeriesPage, SeriesRef,
};
// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// The strictest age rating an account may read (`AgeLimit`), present only when the rating is above zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgeLimit {
    pub rating: i32,
    /// Whether books without a rating are allowed too (`includeUnrated`).
    pub include_unrated: bool,
}

/// A reader's account on the library (`LinkedAccount`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedAccount {
    pub id: String,
    pub name: String,
    /// When the library made the account, as Java's `Instant.toString()` writes it.
    pub created_at: String,
    pub can_download: bool,
    pub age_limit: Option<AgeLimit>,
}

/// One section of the library an account lists (`LibrarySection`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySection {
    pub id: String,
    pub name: String,
}

/// One series as the catalogue lists it (`SeriesListing`).
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesListing {
    pub id: String,
    /// The section it is in.
    pub section: String,
    /// As the library names it, not yet cleaned.
    pub name: String,
    pub sort_name: Option<String>,
    pub created_at: String,
    /// Changes whenever the series' books do; kept as it came.
    pub revision: String,
    pub word_count: i64,
    pub pages: i32,
    pub pages_read: i32,
    pub last_read_at: Option<String>,
}

/// A writer, by the library's ID (`Person`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
}

/// One book of a series (`BookListing`).
#[derive(Debug, Clone, PartialEq)]
pub struct BookListing {
    pub id: String,
    /// Its number in the series, when it has one.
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
    /// Each file's extension, such as `.epub`; empty when the file has none.
    pub formats: Vec<String>,
    pub created_at: Option<String>,
    pub tags: Vec<String>,
}
