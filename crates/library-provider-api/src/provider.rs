use std::future::Future;
use std::pin::Pin;

use crate::{BookListing, LibrarySection, LinkedAccount, Person, PersonDetail, SeriesListing};

pub type Call<'a, T> = Pin<Box<dyn Future<Output = Result<T, LibraryFailure>> + Send + 'a>>;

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

    pub const CONTENT: [Self; 4] = [
        Self::DOWNLOAD_DENIED,
        Self::BOOK_NOT_FOUND,
        Self::TOO_LARGE,
        Self::INCOMPLETE,
    ];

    #[must_use]
    pub fn of(code: &str) -> Option<Self> {
        Self::CODES.into_iter().find(|known| known.0 == code)
    }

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    PasswordExchange,
    ProgressWrite,
    ChangeFeed,
    ReadingLists,
    Annotations,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryInstallation {
    pub install_id: Option<String>,
    pub version: String,
    pub administrator: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page: u32,
    pub size: u32,
}

impl PageRequest {
    #[must_use]
    pub const fn new(page: u32, size: u32) -> Option<Self> {
        if page >= 1 && size >= 1 && size <= 500 {
            Some(Self { page, size })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogPage {
    pub rows: Vec<SeriesListing>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesRef {
    pub id: String,
    pub section: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesPage {
    pub rows: Vec<SeriesRef>,
    pub has_more: bool,
    pub total: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeriesFilter {
    Author(String),
    Collection(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesMetadata {
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub release_year: Option<i32>,
    pub writers: Vec<String>,
    pub total_count: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryCollection {
    pub id: String,
    pub title: Option<String>,
    pub item_count: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRef {
    pub id: String,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentReceipt {
    pub bytes: u64,
    pub sha256: String,
    pub declared_bytes: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Last(u64),
    From(u64, u64),
}

impl Span {
    #[must_use]
    pub const fn most(self) -> u64 {
        match self {
            Self::Last(size) | Self::From(_, size) => size,
        }
    }

    #[must_use]
    pub fn asked(self) -> String {
        match self {
            Self::Last(size) => format!("bytes=-{size}"),
            Self::From(start, size) => format!("bytes={start}-{}", start.saturating_add(size.saturating_sub(1))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub start: u64,
    pub size: u64,
    pub whole: u64,
}

impl Placed {
    #[must_use]
    pub fn read(content_range: &str) -> Option<Self> {
        let (span, whole) = content_range.trim().strip_prefix("bytes ")?.split_once('/')?;
        let (start, last) = span.split_once('-')?;
        let [start, last, whole] = [start, last, whole].map(|number| number.trim().parse::<u64>().ok());
        let (start, last, whole) = (start?, last?, whole?);
        (start <= last && last < whole).then(|| Self {
            start,
            size: last - start + 1,
            whole,
        })
    }

    #[must_use]
    pub const fn answers(self, span: Span) -> bool {
        match span {
            Span::Last(size) => self.start + self.size == self.whole && self.size <= size,
            Span::From(start, size) => self.start == start && self.size <= size,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub placed: Placed,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProgressLocator {
    pub book: String,
    pub section: Option<i32>,
    pub anchor: Option<String>,
    pub fraction: Option<f64>,
    pub locator: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangePage {
    pub changes: Vec<CatalogChange>,
    pub cursor: String,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CatalogChange {
    Changed(SeriesListing),
    Removed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingList {
    pub id: String,
    pub title: String,
    pub item_count: i32,
    pub promoted: bool,
    pub owner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingListItem {
    pub id: String,
    pub order: i32,
    pub series: String,
    pub book: String,
}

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

pub trait LibraryProvider: Send + Sync {
    fn kind(&self) -> &'static str;
    fn capabilities(&self) -> &[Capability];
    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation>;
    fn exchange<'a>(&'a self, _username: &'a str, _password: &'a str) -> Call<'a, String> {
        unsupported()
    }
    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount>;
    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>>;
    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage>;
    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>>;
    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>>;
    fn series<'a>(&'a self, link: &'a str, page: PageRequest, filter: Option<&'a SeriesFilter>)
    -> Call<'a, SeriesPage>;
    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef>;
    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata>;
    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>>;
    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>>;
    fn people<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<PersonDetail>> {
        unsupported()
    }
    fn portrait<'a>(&'a self, _link: &'a str, _person: &'a str) -> Call<'a, Cover> {
        unsupported()
    }
    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>>;
    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover>;
    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt>;
    fn part<'a>(&'a self, _link: &'a str, _book: &'a str, _span: Span) -> Call<'a, Part> {
        unsupported()
    }
    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>>;
    fn write_progress<'a>(&'a self, _link: &'a str, _book: &'a str, _position: &'a ProgressLocator) -> Call<'a, ()> {
        unsupported()
    }
    fn changes<'a>(&'a self, _link: &'a str, _since: Option<&'a str>) -> Call<'a, ChangePage> {
        unsupported()
    }
    fn reading_lists<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<ReadingList>> {
        unsupported()
    }
    fn reading_list_items<'a>(&'a self, _link: &'a str, _list: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        unsupported()
    }
    fn create_reading_list<'a>(&'a self, _link: &'a str, _title: &'a str) -> Call<'a, ReadingList> {
        unsupported()
    }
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

#[cfg(test)]
mod tests;
