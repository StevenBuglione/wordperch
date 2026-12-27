use wordperch_library_provider_api::{
    BookListing, BookRef, Call, Capability, CatalogPage, ChangePage, ContentReceipt, ContentSink, Cover,
    LibraryCollection, LibraryInstallation, LibraryProvider, LibrarySection, LinkedAccount, PageRequest, Part, Person,
    PersonDetail, ProgressLocator, ReadingList, ReadingListItem, SeriesFilter, SeriesMetadata, SeriesPage, SeriesRef,
    Span,
};

#[derive(Clone, Debug)]
pub enum Pair<L, W> {
    Folder(L),
    Component(W),
}

impl<L, W> wordperch_kavita_api::client::Adapt<L, W> for super::LibraryClient<Pair<L, W>> {
    #[inline]
    fn local(value: L) -> Self {
        Self::Connected(Pair::Folder(value))
    }
    #[inline]
    fn remote(value: W) -> Self {
        Self::Connected(Pair::Component(value))
    }
}

impl<L: LibraryProvider, W: LibraryProvider> LibraryProvider for Pair<L, W> {
    #[inline]
    fn kind(&self) -> &'static str {
        match self {
            Self::Folder(value) => value.kind(),
            Self::Component(value) => value.kind(),
        }
    }
    #[inline]
    fn capabilities(&self) -> &[Capability] {
        match self {
            Self::Folder(value) => value.capabilities(),
            Self::Component(value) => value.capabilities(),
        }
    }
    #[inline]
    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation> {
        match self {
            Self::Folder(value) => value.installation(owner),
            Self::Component(value) => value.installation(owner),
        }
    }
    #[inline]
    fn exchange<'a>(&'a self, username: &'a str, password: &'a str) -> Call<'a, String> {
        match self {
            Self::Folder(value) => value.exchange(username, password),
            Self::Component(value) => value.exchange(username, password),
        }
    }
    #[inline]
    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount> {
        match self {
            Self::Folder(value) => value.account(link),
            Self::Component(value) => value.account(link),
        }
    }
    #[inline]
    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>> {
        match self {
            Self::Folder(value) => value.libraries(link),
            Self::Component(value) => value.libraries(link),
        }
    }
    #[inline]
    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        match self {
            Self::Folder(value) => value.catalog(link, page),
            Self::Component(value) => value.catalog(link, page),
        }
    }
    #[inline]
    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        match self {
            Self::Folder(value) => value.books(link, series),
            Self::Component(value) => value.books(link, series),
        }
    }
    #[inline]
    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        match self {
            Self::Folder(value) => value.reading_order(link, series),
            Self::Component(value) => value.reading_order(link, series),
        }
    }
    #[inline]
    fn series<'a>(
        &'a self,
        link: &'a str,
        page: PageRequest,
        filter: Option<&'a SeriesFilter>,
    ) -> Call<'a, SeriesPage> {
        match self {
            Self::Folder(value) => value.series(link, page, filter),
            Self::Component(value) => value.series(link, page, filter),
        }
    }
    #[inline]
    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef> {
        match self {
            Self::Folder(value) => value.series_detail(link, series),
            Self::Component(value) => value.series_detail(link, series),
        }
    }
    #[inline]
    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        match self {
            Self::Folder(value) => value.series_metadata(link, series),
            Self::Component(value) => value.series_metadata(link, series),
        }
    }
    #[inline]
    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        match self {
            Self::Folder(value) => value.search(link, query),
            Self::Component(value) => value.search(link, query),
        }
    }
    #[inline]
    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>> {
        match self {
            Self::Folder(value) => value.authors(link),
            Self::Component(value) => value.authors(link),
        }
    }
    #[inline]
    fn people<'a>(&'a self, link: &'a str) -> Call<'a, Vec<PersonDetail>> {
        match self {
            Self::Folder(value) => value.people(link),
            Self::Component(value) => value.people(link),
        }
    }
    #[inline]
    fn portrait<'a>(&'a self, link: &'a str, person: &'a str) -> Call<'a, Cover> {
        match self {
            Self::Folder(value) => value.portrait(link, person),
            Self::Component(value) => value.portrait(link, person),
        }
    }
    #[inline]
    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        match self {
            Self::Folder(value) => value.collections(link),
            Self::Component(value) => value.collections(link),
        }
    }
    #[inline]
    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover> {
        match self {
            Self::Folder(value) => value.cover(link, series, book),
            Self::Component(value) => value.cover(link, series, book),
        }
    }
    #[inline]
    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        match self {
            Self::Folder(value) => value.content(link, book, limit, sink),
            Self::Component(value) => value.content(link, book, limit, sink),
        }
    }
    #[inline]
    fn part<'a>(&'a self, link: &'a str, book: &'a str, span: Span) -> Call<'a, Part> {
        match self {
            Self::Folder(value) => value.part(link, book, span),
            Self::Component(value) => value.part(link, book, span),
        }
    }
    #[inline]
    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        match self {
            Self::Folder(value) => value.progress(link, book),
            Self::Component(value) => value.progress(link, book),
        }
    }
    #[inline]
    fn write_progress<'a>(&'a self, link: &'a str, book: &'a str, position: &'a ProgressLocator) -> Call<'a, ()> {
        match self {
            Self::Folder(value) => value.write_progress(link, book, position),
            Self::Component(value) => value.write_progress(link, book, position),
        }
    }
    #[inline]
    fn changes<'a>(&'a self, link: &'a str, since: Option<&'a str>) -> Call<'a, ChangePage> {
        match self {
            Self::Folder(value) => value.changes(link, since),
            Self::Component(value) => value.changes(link, since),
        }
    }
    #[inline]
    fn reading_lists<'a>(&'a self, link: &'a str) -> Call<'a, Vec<ReadingList>> {
        match self {
            Self::Folder(value) => value.reading_lists(link),
            Self::Component(value) => value.reading_lists(link),
        }
    }
    #[inline]
    fn reading_list_items<'a>(&'a self, link: &'a str, list: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        match self {
            Self::Folder(value) => value.reading_list_items(link, list),
            Self::Component(value) => value.reading_list_items(link, list),
        }
    }
    #[inline]
    fn create_reading_list<'a>(&'a self, link: &'a str, title: &'a str) -> Call<'a, ReadingList> {
        match self {
            Self::Folder(value) => value.create_reading_list(link, title),
            Self::Component(value) => value.create_reading_list(link, title),
        }
    }
    #[inline]
    fn add_to_reading_list<'a>(
        &'a self,
        link: &'a str,
        list: &'a str,
        series: &'a str,
        book: Option<&'a str>,
    ) -> Call<'a, ()> {
        match self {
            Self::Folder(value) => value.add_to_reading_list(link, list, series, book),
            Self::Component(value) => value.add_to_reading_list(link, list, series, book),
        }
    }
    #[inline]
    fn remove_from_reading_list<'a>(&'a self, link: &'a str, list: &'a str, item: &'a str) -> Call<'a, ()> {
        match self {
            Self::Folder(value) => value.remove_from_reading_list(link, list, item),
            Self::Component(value) => value.remove_from_reading_list(link, list, item),
        }
    }
}
