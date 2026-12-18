//! The library provider itself (Kotlin `LibraryProvider`, plugin API 1.1): one library WordPerch reads from, such as
//! Kavita, a WebAssembly library plugin (#209) or a library that speaks the WordPerch Library Protocol later.
//!
//! Core decides who may read what. A provider answers only for the account a link names, enforcing the library's own
//! visibility rules (sections, age ratings, download rights), and core narrows the answer further. Core parses every
//! book: a provider supplies bytes, never positions or text. Identifiers are opaque text. Every failure is a
//! [`LibraryFailure`] with one of the contract's codes. An optional operation whose [`Capability`] a provider does not
//! declare fails with [`LibraryFailure::UNSUPPORTED`], which is what the trait's defaults do.
//!
//! A link (`ReaderLink` in Kotlin) is the reader's credential for the library, such as a Kavita API key. It is passed
//! as text; nothing here logs it, and a failure never carries it.

use std::future::Future;
use std::pin::Pin;

use crate::{BookListing, LibrarySection, LinkedAccount, Person, SeriesListing};

/// What a provider's operation returns.
pub type Call<'a, T> = Pin<Box<dyn Future<Output = Result<T, LibraryFailure>> + Send + 'a>>;

/// A failure with a code core can act on (Kotlin `LibraryFailure`). The codes are part of the contract; a provider adds
/// no others. It holds only the code, so it can never show a credential, a passage or a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LibraryFailure(&'static str);

impl LibraryFailure {
    pub const UNAVAILABLE: Self = Self("upstream_unavailable");
    pub const KEY_REJECTED: Self = Self("upstream_key_rejected");
    pub const CREDENTIALS_REJECTED: Self = Self("upstream_credentials_rejected");
    pub const ACCESS_DENIED: Self = Self("upstream_access_denied");
    pub const NOT_FOUND: Self = Self("upstream_not_found");
    pub const CONTRACT: Self = Self("upstream_contract");
    pub const VERSION: Self = Self("upstream_version");
    pub const REDIRECT_DENIED: Self = Self("upstream_redirect_denied");
    pub const TLS_ERROR: Self = Self("upstream_tls_error");
    pub const DNS_ERROR: Self = Self("upstream_dns_error");
    pub const UNSUPPORTED: Self = Self("upstream_unsupported");
    pub const DOWNLOAD_DENIED: Self = Self("download_denied");
    pub const BOOK_NOT_FOUND: Self = Self("book_not_found");
    pub const TOO_LARGE: Self = Self("epub_size_limit");
    pub const INCOMPLETE: Self = Self("incomplete_epub");

    /// Every code a provider may use.
    pub const CODES: [Self; 15] = [
        Self::UNAVAILABLE,
        Self::KEY_REJECTED,
        Self::CREDENTIALS_REJECTED,
        Self::ACCESS_DENIED,
        Self::NOT_FOUND,
        Self::CONTRACT,
        Self::VERSION,
        Self::REDIRECT_DENIED,
        Self::TLS_ERROR,
        Self::DNS_ERROR,
        Self::UNSUPPORTED,
        Self::DOWNLOAD_DENIED,
        Self::BOOK_NOT_FOUND,
        Self::TOO_LARGE,
        Self::INCOMPLETE,
    ];

    /// The codes about one book's file rather than the library; core reports them to the reader as they are.
    pub const CONTENT: [Self; 4] = [
        Self::DOWNLOAD_DENIED,
        Self::BOOK_NOT_FOUND,
        Self::TOO_LARGE,
        Self::INCOMPLETE,
    ];

    /// The contract's failure named `code`, or `None` for text that is no code of the contract.
    #[must_use]
    pub fn of(code: &str) -> Option<Self> {
        Self::CODES.into_iter().find(|known| known.0 == code)
    }

    /// The code, such as `upstream_key_rejected`.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        self.0
    }
}

impl std::fmt::Display for LibraryFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for LibraryFailure {}

/// An optional ability a provider declares (Kotlin `LibraryCapability`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    /// [`LibraryProvider::exchange`]: sign-in by username and password.
    PasswordExchange,
    /// [`LibraryProvider::write_progress`]: positions flow back to the library (#92).
    ProgressWrite,
    /// [`LibraryProvider::changes`]: an incremental change feed.
    ChangeFeed,
    /// The reading-list operations.
    ReadingLists,
    /// Highlights and notes exchanged with the library (#92). No operation yet.
    Annotations,
}

/// The installation behind an owner's credential (`LibraryInstallation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryInstallation {
    /// Stable for the life of the library; `None` when the credential's account may not read it.
    pub install_id: Option<String>,
    pub version: String,
    /// Whether the credential's account administers the library.
    pub administrator: bool,
}

/// One page of a listing (`PageRequest`): `page` counts from 1 and holds 1 to 500 items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page: u32,
    pub size: u32,
}

impl PageRequest {
    /// A page, or `None` when `page` is 0 or `size` is outside 1 to 500 (Kotlin's `require`).
    #[must_use]
    pub const fn new(page: u32, size: u32) -> Option<Self> {
        if page >= 1 && size >= 1 && size <= 500 {
            Some(Self { page, size })
        } else {
            None
        }
    }
}

/// A page of the catalogue (`CatalogPage`).
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogPage {
    pub rows: Vec<SeriesListing>,
    pub has_more: bool,
}

/// One series as the library names it (`SeriesRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesRef {
    pub id: String,
    pub section: String,
    pub name: String,
}

/// A page of series, newest first (`SeriesPage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesPage {
    pub rows: Vec<SeriesRef>,
    pub has_more: bool,
    pub total: Option<i32>,
}

/// What narrows a listing of series (`SeriesFilter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeriesFilter {
    /// The writer's person ID.
    Author(String),
    /// A collection's ID.
    Collection(String),
}

/// A series' descriptive metadata (`SeriesMetadata`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesMetadata {
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub release_year: Option<i32>,
    pub writers: Vec<String>,
    /// How many books the series has in all, as the library's own metadata says; `None` when it doesn't (#136).
    pub total_count: Option<i32>,
}

/// A collection the account can see (`LibraryCollection`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryCollection {
    pub id: String,
    pub title: Option<String>,
    pub item_count: Option<i32>,
}

/// One readable file of a series, with its own title when it has one (`BookRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRef {
    pub id: String,
    pub title: Option<String>,
}

/// A cover: JPEG, PNG, WebP or GIF, at most 2 MiB (`Cover`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// What [`LibraryProvider::content`] wrote: its length, its SHA-256 in lowercase hex, and the length the library
/// promised (`ContentReceipt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentReceipt {
    pub bytes: u64,
    pub sha256: String,
    pub declared_bytes: Option<i64>,
}

/// A position as the library records it (`ProgressLocator`): each part optional. `section` is the zero-based spine
/// section (Kavita's page in an EPUB), `anchor` an element path inside it, `fraction` how far through the book from 0
/// to 1, `locator` a position string core may understand.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProgressLocator {
    pub book: String,
    pub section: Option<i32>,
    pub anchor: Option<String>,
    pub fraction: Option<f64>,
    pub locator: Option<String>,
    pub updated_at: Option<String>,
}

/// What changed in the catalogue (`ChangePage`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChangePage {
    pub changes: Vec<CatalogChange>,
    pub cursor: String,
    pub has_more: bool,
}

/// One change (`CatalogChange`).
#[derive(Debug, Clone, PartialEq)]
pub enum CatalogChange {
    Changed(SeriesListing),
    Removed(String),
}

/// A reading list the library keeps (`ReadingList`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingList {
    pub id: String,
    pub title: String,
    pub item_count: i32,
    pub promoted: bool,
    pub owner: Option<String>,
}

/// One book on a reading list (`ReadingListItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingListItem {
    pub id: String,
    pub order: i32,
    pub series: String,
    pub book: String,
}

/// Where a provider writes a book's bytes (`ContentSink`). Core owns the destination, so a book never has to fit in
/// memory. A failure to write ends the transfer.
pub trait ContentSink: Send {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> Call<'a, ()>;
}

impl ContentSink for Vec<u8> {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> Call<'a, ()> {
        self.extend_from_slice(bytes);
        Box::pin(async { Ok(()) })
    }
}

fn unsupported<'a, T: Send + 'a>() -> Call<'a, T> {
    Box::pin(async { Err(LibraryFailure::UNSUPPORTED) })
}

/// A library WordPerch reads from (Kotlin `LibraryProvider`). See the module's documentation.
pub trait LibraryProvider: Send + Sync {
    /// A short, stable name for this kind of library, such as `kavita`.
    fn kind(&self) -> &'static str;
    /// What it can do beyond the required operations. Fixed for the provider's life.
    fn capabilities(&self) -> &[Capability];
    /// Checks the connection with an owner's credential: the installation's identity and version.
    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation>;
    /// Exchanges a username and password for a link. The password is not kept.
    fn exchange<'a>(&'a self, _username: &'a str, _password: &'a str) -> Call<'a, String> {
        unsupported()
    }
    /// Who `link` belongs to and what the library lets that account do.
    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount>;
    /// The sections the account may read.
    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>>;
    /// A page of every series the account can see, in a stable order, for core's catalogue mirror.
    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage>;
    /// The books of one series, in reading order, with the metadata the library read from each file.
    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>>;
    /// The readable files of a series in reading order.
    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>>;
    /// One page of series, newest first, optionally narrowed to an author or a collection.
    fn series<'a>(&'a self, link: &'a str, page: PageRequest, filter: Option<&'a SeriesFilter>)
    -> Call<'a, SeriesPage>;
    /// One series as the library names it.
    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef>;
    /// A series' descriptive metadata.
    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata>;
    /// Series whose title, author or other text matches `query`.
    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>>;
    /// People credited as writers in what the account can see.
    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>>;
    /// Collections the account can see.
    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>>;
    /// A series' cover, or with `book` the cover of one book in it.
    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover>;
    /// Streams one book's file into `sink`, at most `limit` bytes, and reports the SHA-256 of exactly what it wrote.
    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt>;
    /// Where the library's own reader has this account in `book`; `None` when it was never opened there.
    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>>;
    /// Records a position in the library. Needs [`Capability::ProgressWrite`].
    fn write_progress<'a>(&'a self, _link: &'a str, _book: &'a str, _position: &'a ProgressLocator) -> Call<'a, ()> {
        unsupported()
    }
    /// What changed after `since`, a cursor from a previous answer, or everything. Needs [`Capability::ChangeFeed`].
    fn changes<'a>(&'a self, _link: &'a str, _since: Option<&'a str>) -> Call<'a, ChangePage> {
        unsupported()
    }
    /// The account's reading lists. Needs [`Capability::ReadingLists`], as do the other list operations.
    fn reading_lists<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<ReadingList>> {
        unsupported()
    }
    fn reading_list_items<'a>(&'a self, _link: &'a str, _list: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        unsupported()
    }
    fn create_reading_list<'a>(&'a self, _link: &'a str, _title: &'a str) -> Call<'a, ReadingList> {
        unsupported()
    }
    /// Adds one book of a series, or the whole series when `book` is `None`.
    fn add_to_reading_list<'a>(
        &'a self,
        _link: &'a str,
        _list: &'a str,
        _series: &'a str,
        _book: Option<&'a str>,
    ) -> Call<'a, ()> {
        unsupported()
    }
    fn remove_from_reading_list<'a>(&'a self, _link: &'a str, _list: &'a str, _item: &'a str) -> Call<'a, ()> {
        unsupported()
    }
}
