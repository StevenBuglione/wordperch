use std::task::{Context, Poll, Waker};

use super::*;

struct Shelf;

fn answered<T>(mut call: Call<'_, T>) -> Result<T, LibraryFailure> {
    match call.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => answer,
        Poll::Pending => Err(LibraryFailure::UNAVAILABLE),
    }
}

fn empty<'a, T: Default + Send + 'a>() -> Call<'a, T> {
    Box::pin(async { Ok(T::default()) })
}

impl LibraryProvider for Shelf {
    fn kind(&self) -> &'static str {
        "shelf"
    }
    fn capabilities(&self) -> &[Capability] {
        &[]
    }
    fn installation<'a>(&'a self, _owner: &'a str) -> Call<'a, LibraryInstallation> {
        unsupported()
    }
    fn account<'a>(&'a self, _link: &'a str) -> Call<'a, LinkedAccount> {
        unsupported()
    }
    fn libraries<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<LibrarySection>> {
        empty()
    }
    fn catalog<'a>(&'a self, _link: &'a str, _page: PageRequest) -> Call<'a, CatalogPage> {
        unsupported()
    }
    fn books<'a>(&'a self, _link: &'a str, _series: &'a str) -> Call<'a, Vec<BookListing>> {
        empty()
    }
    fn reading_order<'a>(&'a self, _link: &'a str, _series: &'a str) -> Call<'a, Vec<BookRef>> {
        empty()
    }
    fn series<'a>(
        &'a self,
        _link: &'a str,
        _page: PageRequest,
        _filter: Option<&'a SeriesFilter>,
    ) -> Call<'a, SeriesPage> {
        unsupported()
    }
    fn series_detail<'a>(&'a self, _link: &'a str, _series: &'a str) -> Call<'a, SeriesRef> {
        unsupported()
    }
    fn series_metadata<'a>(&'a self, _link: &'a str, _series: &'a str) -> Call<'a, SeriesMetadata> {
        unsupported()
    }
    fn search<'a>(&'a self, _link: &'a str, _query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        empty()
    }
    fn authors<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<Person>> {
        empty()
    }
    fn collections<'a>(&'a self, _link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        empty()
    }
    fn cover<'a>(&'a self, _link: &'a str, _series: &'a str, _book: Option<&'a str>) -> Call<'a, Cover> {
        unsupported()
    }
    fn content<'a>(
        &'a self,
        _link: &'a str,
        _book: &'a str,
        _limit: u64,
        _sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        unsupported()
    }
    fn progress<'a>(&'a self, _link: &'a str, _book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        empty()
    }
}

#[test]
fn a_library_that_only_lists_books_says_it_can_do_nothing_else() {
    let place = ProgressLocator::default();
    let said = [
        answered(Shelf.exchange("ann", "word")).err(),
        answered(Shelf.people("link")).err(),
        answered(Shelf.portrait("link", "person")).err(),
        answered(Shelf.write_progress("link", "book", &place)).err(),
        answered(Shelf.changes("link", None)).err(),
        answered(Shelf.reading_lists("link")).err(),
        answered(Shelf.reading_list_items("link", "list")).err(),
        answered(Shelf.create_reading_list("link", "Winter")).err(),
        answered(Shelf.add_to_reading_list("link", "list", "series", None)).err(),
        answered(Shelf.remove_from_reading_list("link", "list", "item")).err(),
    ];
    assert_eq!(said, [Some(LibraryFailure::UNSUPPORTED); 10]);
    assert_eq!(answered(Shelf.authors("link")).map(|people| people.len()), Ok(0));
}

#[test]
fn a_failure_is_known_by_its_code() {
    for failure in LibraryFailure::CODES {
        assert_eq!(LibraryFailure::of(failure.reason()), Some(failure));
        assert_eq!(failure.to_string(), failure.reason());
    }
    assert_eq!(LibraryFailure::of("anything else"), None);
}

#[test]
fn a_page_starts_at_one_and_holds_at_most_five_hundred() {
    assert_eq!(PageRequest::new(1, 500), Some(PageRequest { page: 1, size: 500 }));
    for (page, size) in [(0, 10), (1, 0), (1, 501)] {
        assert_eq!(PageRequest::new(page, size), None, "{page}, {size}");
    }
}

#[test]
fn a_book_can_be_read_into_memory() {
    let mut book = Vec::new();
    for part in ["one ", "two"] {
        assert_eq!(answered(ContentSink::write(&mut book, part.as_bytes())), Ok(()));
    }
    assert_eq!(book, b"one two");
}
