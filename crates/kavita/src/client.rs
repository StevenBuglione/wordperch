use std::future::Future;
use std::path::Path;

use wordperch_library_provider_api::{
    BookListing, ContentSink, LibraryCollection, LibrarySection, LinkedAccount, Part, Person, PersonDetail,
    ProgressLocator, SeriesMetadata, SeriesRef, Span,
};

use crate::browse::{Filter, SeriesPage};
use crate::catalog::{Page, ReadingList, ReadingListItem, Series};
use crate::cover::Cover;
use crate::download::Receipt;
use crate::setup::{Found, Installation};
use crate::{Account, Failure, Kavita, TrustError};

impl wordperch_kavita_api::client::Client for Kavita {
    #[inline]
    fn new(base: &str, ca: Option<&Path>) -> Result<Self, TrustError> {
        Self::new(base, ca)
    }

    #[inline]
    fn newest_series(
        &self,
        key: &str,
        page: u32,
        size: u32,
        filter: Option<Filter>,
    ) -> impl Future<Output = Result<SeriesPage, Failure>> + Send {
        Self::newest_series(self, key, page, size, filter)
    }

    #[inline]
    fn writers(&self, key: &str) -> impl Future<Output = Result<Vec<Person>, Failure>> + Send {
        Self::writers(self, key)
    }

    #[inline]
    fn people(&self, key: &str) -> impl Future<Output = Result<Vec<PersonDetail>, Failure>> + Send {
        Self::people(self, key)
    }

    #[inline]
    fn portrait(&self, key: &str, person: &str) -> impl Future<Output = Result<Cover, Failure>> + Send {
        Self::portrait(self, key, person)
    }

    #[inline]
    fn collections(&self, key: &str) -> impl Future<Output = Result<Vec<LibraryCollection>, Failure>> + Send {
        Self::collections(self, key)
    }

    #[inline]
    fn search(&self, key: &str, query: &str) -> impl Future<Output = Result<Vec<SeriesRef>, Failure>> + Send {
        Self::search(self, key, query)
    }

    #[inline]
    fn metadata(&self, key: &str, series: &str) -> impl Future<Output = Result<SeriesMetadata, Failure>> + Send {
        Self::metadata(self, key, series)
    }

    #[inline]
    fn progress(&self, key: &str, book: &str) -> impl Future<Output = Result<Option<ProgressLocator>, Failure>> + Send {
        Self::progress(self, key, book)
    }

    #[inline]
    fn linked(&self, key: &str) -> impl Future<Output = Result<LinkedAccount, Failure>> + Send {
        Self::linked(self, key)
    }

    #[inline]
    fn libraries(&self, key: &str) -> impl Future<Output = Result<Vec<LibrarySection>, Failure>> + Send {
        Self::libraries(self, key)
    }

    #[inline]
    fn catalog_page(&self, key: &str, page: u32, size: u32) -> impl Future<Output = Result<Page, Failure>> + Send {
        Self::catalog_page(self, key, page, size)
    }

    #[inline]
    fn reading_lists(&self, key: &str) -> impl Future<Output = Result<Vec<ReadingList>, Failure>> + Send {
        Self::reading_lists(self, key)
    }

    #[inline]
    fn reading_list_items(
        &self,
        key: &str,
        list: &str,
    ) -> impl Future<Output = Result<Vec<ReadingListItem>, Failure>> + Send {
        Self::reading_list_items(self, key, list)
    }

    #[inline]
    fn create_reading_list(&self, key: &str, title: &str) -> impl Future<Output = Result<ReadingList, Failure>> + Send {
        Self::create_reading_list(self, key, title)
    }

    #[inline]
    fn add_to_reading_list(
        &self,
        key: &str,
        list: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> impl Future<Output = Result<(), Failure>> + Send {
        Self::add_to_reading_list(self, key, list, series, chapter)
    }

    #[inline]
    fn remove_from_reading_list(
        &self,
        key: &str,
        list: &str,
        item: &str,
    ) -> impl Future<Output = Result<(), Failure>> + Send {
        Self::remove_from_reading_list(self, key, list, item)
    }

    #[inline]
    fn books(&self, key: &str, series: &str) -> impl Future<Output = Result<Vec<BookListing>, Failure>> + Send {
        Self::books(self, key, series)
    }

    #[inline]
    fn reading_order(&self, key: &str, series: &str) -> impl Future<Output = Result<Vec<String>, Failure>> + Send {
        Self::reading_order(self, key, series)
    }

    #[inline]
    fn files(
        &self,
        key: &str,
        series: &str,
    ) -> impl Future<Output = Result<Vec<(String, Option<String>)>, Failure>> + Send {
        Self::files(self, key, series)
    }

    #[inline]
    fn series(&self, key: &str, series: &str) -> impl Future<Output = Result<Series, Failure>> + Send {
        Self::series(self, key, series)
    }

    #[inline]
    fn reader_progress(
        &self,
        key: &str,
        chapter: &str,
    ) -> impl Future<Output = Option<wordperch_core::reading::kavita::ProgressLocator>> + Send {
        Self::reader_progress(self, key, chapter)
    }

    #[inline]
    fn cover(
        &self,
        key: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> impl Future<Output = Result<Cover, Failure>> + Send {
        Self::cover(self, key, series, chapter)
    }

    #[inline]
    fn download(
        &self,
        key: &str,
        chapter: &str,
        path: &Path,
        limit: u64,
    ) -> impl Future<Output = Result<Receipt, Failure>> + Send {
        Self::download(self, key, chapter, path, limit)
    }

    #[inline]
    fn stream(
        &self,
        key: &str,
        chapter: &str,
        limit: u64,
        sink: &mut dyn ContentSink,
    ) -> impl Future<Output = Result<Receipt, Failure>> + Send {
        Self::stream(self, key, chapter, limit, sink)
    }

    #[inline]
    fn part(&self, key: &str, chapter: &str, span: Span) -> impl Future<Output = Result<Part, Failure>> + Send {
        Self::part(self, key, chapter, span)
    }

    #[inline]
    fn account(&self, key: &str) -> impl Future<Output = Result<Account, Failure>> + Send {
        Self::account(self, key)
    }

    #[inline]
    fn login(&self, username: &str, password: &str) -> impl Future<Output = Result<String, Failure>> + Send {
        Self::login(self, username, password)
    }

    #[inline]
    fn installation(&self, key: &str) -> impl Future<Output = Result<Installation, Failure>> + Send {
        Self::installation(self, key)
    }

    #[inline]
    fn library_names(&self, key: &str) -> impl Future<Output = Result<Vec<String>, Failure>> + Send {
        Self::library_names(self, key)
    }

    #[inline]
    fn found(&self, key: &str) -> impl Future<Output = Result<Found, Failure>> + Send {
        Self::found(self, key)
    }
}
