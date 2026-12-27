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
use crate::{Account, Failure, TrustError};

pub trait Client: std::fmt::Debug + Clone + Send + Sync + Sized + 'static {
    fn new(base: &str, ca: Option<&Path>) -> Result<Self, TrustError>;
    fn newest_series(
        &self,
        key: &str,
        page: u32,
        size: u32,
        filter: Option<Filter>,
    ) -> impl Future<Output = Result<SeriesPage, Failure>> + Send;
    fn writers(&self, key: &str) -> impl Future<Output = Result<Vec<Person>, Failure>> + Send;
    fn people(&self, key: &str) -> impl Future<Output = Result<Vec<PersonDetail>, Failure>> + Send;
    fn portrait(&self, key: &str, person: &str) -> impl Future<Output = Result<Cover, Failure>> + Send;
    fn collections(&self, key: &str) -> impl Future<Output = Result<Vec<LibraryCollection>, Failure>> + Send;
    fn search(&self, key: &str, query: &str) -> impl Future<Output = Result<Vec<SeriesRef>, Failure>> + Send;
    fn metadata(&self, key: &str, series: &str) -> impl Future<Output = Result<SeriesMetadata, Failure>> + Send;
    fn progress(&self, key: &str, book: &str) -> impl Future<Output = Result<Option<ProgressLocator>, Failure>> + Send;
    fn linked(&self, key: &str) -> impl Future<Output = Result<LinkedAccount, Failure>> + Send;
    fn libraries(&self, key: &str) -> impl Future<Output = Result<Vec<LibrarySection>, Failure>> + Send;
    fn catalog_page(&self, key: &str, page: u32, size: u32) -> impl Future<Output = Result<Page, Failure>> + Send;
    fn reading_lists(&self, key: &str) -> impl Future<Output = Result<Vec<ReadingList>, Failure>> + Send;
    fn reading_list_items(
        &self,
        key: &str,
        list: &str,
    ) -> impl Future<Output = Result<Vec<ReadingListItem>, Failure>> + Send;
    fn create_reading_list(&self, key: &str, title: &str) -> impl Future<Output = Result<ReadingList, Failure>> + Send;
    fn add_to_reading_list(
        &self,
        key: &str,
        list: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> impl Future<Output = Result<(), Failure>> + Send;
    fn remove_from_reading_list(
        &self,
        key: &str,
        list: &str,
        item: &str,
    ) -> impl Future<Output = Result<(), Failure>> + Send;
    fn books(&self, key: &str, series: &str) -> impl Future<Output = Result<Vec<BookListing>, Failure>> + Send;
    fn reading_order(&self, key: &str, series: &str) -> impl Future<Output = Result<Vec<String>, Failure>> + Send;
    fn files(
        &self,
        key: &str,
        series: &str,
    ) -> impl Future<Output = Result<Vec<(String, Option<String>)>, Failure>> + Send;
    fn series(&self, key: &str, series: &str) -> impl Future<Output = Result<Series, Failure>> + Send;
    fn reader_progress(
        &self,
        key: &str,
        chapter: &str,
    ) -> impl Future<Output = Option<wordperch_core::reading::kavita::ProgressLocator>> + Send;
    fn cover(
        &self,
        key: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> impl Future<Output = Result<Cover, Failure>> + Send;
    fn download(
        &self,
        key: &str,
        chapter: &str,
        path: &Path,
        limit: u64,
    ) -> impl Future<Output = Result<Receipt, Failure>> + Send;
    fn stream(
        &self,
        key: &str,
        chapter: &str,
        limit: u64,
        sink: &mut dyn ContentSink,
    ) -> impl Future<Output = Result<Receipt, Failure>> + Send;
    fn part(&self, key: &str, chapter: &str, span: Span) -> impl Future<Output = Result<Part, Failure>> + Send;
    fn account(&self, key: &str) -> impl Future<Output = Result<Account, Failure>> + Send;
    fn login(&self, username: &str, password: &str) -> impl Future<Output = Result<String, Failure>> + Send;
    fn installation(&self, key: &str) -> impl Future<Output = Result<Installation, Failure>> + Send;
    fn library_names(&self, key: &str) -> impl Future<Output = Result<Vec<String>, Failure>> + Send;
    fn found(&self, key: &str) -> impl Future<Output = Result<Found, Failure>> + Send;
}

pub trait Adapt<L, W>: Sized {
    fn local(value: L) -> Self;
    fn remote(value: W) -> Self;
}
