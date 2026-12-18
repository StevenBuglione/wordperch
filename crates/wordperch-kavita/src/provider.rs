//! Kavita behind the library contract (Kotlin `KavitaLibraryProvider`): each operation makes the Kavita requests the
//! Kotlin provider makes. Kavita's IDs are integers, here their decimal strings; a book is a Kavita chapter.

use wordperch_library_protocol::{
    BookListing, BookRef, Call, Capability, CatalogPage, ContentReceipt, ContentSink, Cover, LibraryCollection,
    LibraryFailure, LibraryInstallation, LibraryProvider, LibrarySection, LinkedAccount, PageRequest, Person,
    ProgressLocator, ReadingList, ReadingListItem, SeriesFilter, SeriesMetadata, SeriesPage, SeriesRef,
};

use crate::browse::Filter;
use crate::catalog::id;
use crate::{Failure, Kavita};

impl From<Failure> for LibraryFailure {
    /// Kavita's failures already carry the contract's codes; anything else would be a contract failure.
    fn from(failure: Failure) -> Self {
        Self::of(failure.0).unwrap_or(Self::CONTRACT)
    }
}

/// Kavita as a [`LibraryProvider`]: sign-in by password and reading lists, no progress write-back or change feed.
#[derive(Debug, Clone)]
pub struct KavitaLibraryProvider {
    client: Kavita,
}

const CAPABILITIES: [Capability; 2] = [Capability::PasswordExchange, Capability::ReadingLists];

impl KavitaLibraryProvider {
    #[must_use]
    pub const fn new(client: Kavita) -> Self {
        Self { client }
    }
}

/// Runs a client call and gives its failure the contract's type.
fn call<'a, T: Send + 'a>(work: impl Future<Output = Result<T, Failure>> + Send + 'a) -> Call<'a, T> {
    Box::pin(async move { work.await.map_err(LibraryFailure::from) })
}

fn list(l: crate::ReadingList) -> ReadingList {
    ReadingList {
        id: l.id.to_string(),
        title: l.title,
        item_count: l.item_count,
        promoted: l.promoted,
        owner: l.owner_user_name,
    }
}

impl LibraryProvider for KavitaLibraryProvider {
    fn kind(&self) -> &'static str {
        "kavita"
    }

    fn capabilities(&self) -> &[Capability] {
        &CAPABILITIES
    }

    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation> {
        call(async move {
            let i = self.client.installation(owner).await?;
            Ok(LibraryInstallation {
                install_id: i.install_id,
                version: i.version,
                administrator: i.administrator,
            })
        })
    }

    fn exchange<'a>(&'a self, username: &'a str, password: &'a str) -> Call<'a, String> {
        call(self.client.login(username, password))
    }

    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount> {
        call(self.client.linked(link))
    }

    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>> {
        call(self.client.libraries(link))
    }

    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        call(async move {
            let found = self.client.catalog_page(link, page.page, page.size).await?;
            Ok(CatalogPage {
                rows: found.rows,
                has_more: found.more,
            })
        })
    }

    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        call(self.client.books(link, series))
    }

    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        call(async move {
            let files = self.client.files(link, series).await?;
            Ok(files.into_iter().map(|(id, title)| BookRef { id, title }).collect())
        })
    }

    fn series<'a>(
        &'a self,
        link: &'a str,
        page: PageRequest,
        filter: Option<&'a SeriesFilter>,
    ) -> Call<'a, SeriesPage> {
        call(async move {
            let filter = match filter {
                None => None,
                Some(SeriesFilter::Author(person)) => Some(Filter::Writer(id(person)?)),
                Some(SeriesFilter::Collection(collection)) => Some(Filter::Collection(id(collection)?)),
            };
            let found = self.client.newest_series(link, page.page, page.size, filter).await?;
            Ok(SeriesPage {
                rows: found.rows,
                has_more: found.more,
                total: found.total,
            })
        })
    }

    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef> {
        call(async move {
            let s = self.client.series(link, series).await?;
            Ok(SeriesRef {
                id: s.id,
                section: s.library_id,
                name: s.name,
            })
        })
    }

    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        call(self.client.metadata(link, series))
    }

    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        call(self.client.search(link, query))
    }

    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>> {
        call(self.client.writers(link))
    }

    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        call(self.client.collections(link))
    }

    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover> {
        call(async move {
            let cover = self.client.cover(link, series, book).await?;
            Ok(Cover {
                content_type: cover.content_type.to_owned(),
                bytes: cover.bytes,
            })
        })
    }

    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        call(async move {
            let r = self.client.stream(link, book, limit, sink).await?;
            Ok(ContentReceipt {
                bytes: r.bytes,
                sha256: r.sha256,
                declared_bytes: r.declared_bytes,
            })
        })
    }

    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        call(self.client.progress(link, book))
    }

    fn reading_lists<'a>(&'a self, link: &'a str) -> Call<'a, Vec<ReadingList>> {
        call(async move { Ok(self.client.reading_lists(link).await?.into_iter().map(list).collect()) })
    }

    fn reading_list_items<'a>(&'a self, link: &'a str, list: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        call(async move {
            let items = self.client.reading_list_items(link, list).await?;
            Ok(items
                .into_iter()
                .map(|i| ReadingListItem {
                    id: i.id.to_string(),
                    order: i.order,
                    series: i.series_id.to_string(),
                    book: i.chapter_id.to_string(),
                })
                .collect())
        })
    }

    fn create_reading_list<'a>(&'a self, link: &'a str, title: &'a str) -> Call<'a, ReadingList> {
        call(async move { Ok(list(self.client.create_reading_list(link, title).await?)) })
    }

    fn add_to_reading_list<'a>(
        &'a self,
        link: &'a str,
        list: &'a str,
        series: &'a str,
        book: Option<&'a str>,
    ) -> Call<'a, ()> {
        call(self.client.add_to_reading_list(link, list, series, book))
    }

    fn remove_from_reading_list<'a>(&'a self, link: &'a str, list: &'a str, item: &'a str) -> Call<'a, ()> {
        call(self.client.remove_from_reading_list(link, list, item))
    }
}
