use crate::bindings::exports::wordperch::plugin::library_people::Guest as People;
use crate::bindings::exports::wordperch::plugin::library_provider::Guest;
use crate::{
    BookListing, BookRef, Capability, CatalogPage, ChangePage, ContentReceipt, CoverImage, Failure, LibraryCollection,
    LibraryInstallation, LibrarySection, LinkedAccount, ListItem, Person, PersonDetail, ProgressLocator, ReadingList,
    SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};

const CONTRACT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub number: i32,
    pub size: i32,
}

pub trait Library {
    fn installation(&self) -> Result<LibraryInstallation, Failure>;
    fn account(&self) -> Result<LinkedAccount, Failure>;
    fn libraries(&self) -> Result<Vec<LibrarySection>, Failure>;
    fn catalog(&self, page: Page) -> Result<CatalogPage, Failure>;
    fn books(&self, series: &str) -> Result<Vec<BookListing>, Failure>;
    fn series(&self, page: Page, filter: Option<&SeriesFilter>) -> Result<SeriesPage, Failure>;
    fn series_detail(&self, series: &str) -> Result<SeriesRef, Failure>;
    fn series_metadata(&self, series: &str) -> Result<SeriesDescription, Failure>;
    fn search(&self, query: &str) -> Result<Vec<SeriesRef>, Failure>;
    fn authors(&self) -> Result<Vec<Person>, Failure>;
    fn collections(&self) -> Result<Vec<LibraryCollection>, Failure>;
    fn cover(&self, series: &str, book: Option<&str>) -> Result<CoverImage, Failure>;
    fn content(&self, book: &str, limit: i64) -> Result<ContentReceipt, Failure>;
    fn progress(&self, book: &str) -> Result<Option<ProgressLocator>, Failure>;

    fn reading_order(&self, series: &str) -> Result<Vec<BookRef>, Failure> {
        let books = self.books(series)?.into_iter();
        Ok(books
            .map(|book| BookRef {
                id: book.id,
                title: book.title,
            })
            .collect())
    }

    fn capabilities(&self) -> Vec<Capability> {
        Vec::new()
    }

    fn people(&self) -> Result<Vec<PersonDetail>, Failure> {
        Err(Failure::Unsupported)
    }

    fn portrait(&self, person: &str) -> Result<CoverImage, Failure> {
        let _ = person;
        Err(Failure::Unsupported)
    }

    fn write_progress(&self, book: &str, position: &ProgressLocator) -> Result<(), Failure> {
        let _ = (book, position);
        Err(Failure::Unsupported)
    }

    fn changes(&self, since: Option<&str>) -> Result<ChangePage, Failure> {
        let _ = since;
        Err(Failure::Unsupported)
    }

    fn reading_lists(&self) -> Result<Vec<ReadingList>, Failure> {
        Err(Failure::Unsupported)
    }

    fn reading_list_items(&self, list: &str) -> Result<Vec<ListItem>, Failure> {
        let _ = list;
        Err(Failure::Unsupported)
    }

    fn create_reading_list(&self, title: &str) -> Result<ReadingList, Failure> {
        let _ = title;
        Err(Failure::Unsupported)
    }

    fn add_to_reading_list(&self, list: &str, series: &str, book: Option<&str>) -> Result<(), Failure> {
        let _ = (list, series, book);
        Err(Failure::Unsupported)
    }

    fn remove_from_reading_list(&self, list: &str, item: &str) -> Result<(), Failure> {
        let _ = (list, item);
        Err(Failure::Unsupported)
    }
}

#[doc(hidden)]
pub trait Exports: 'static {
    type Library: Library + Default;
}

#[doc(hidden)]
pub fn checked<T: Exports>() {
    drop(T::Library::default());
}

type Told<T> = Result<T, String>;

fn told<T>(answer: Result<T, Failure>) -> Told<T> {
    answer.map_err(|failure| failure.code().to_owned())
}

fn library<T: Exports>() -> T::Library {
    T::Library::default()
}

impl<T: Exports> People for T {
    fn people(_: String) -> Told<Vec<PersonDetail>> {
        told(library::<T>().people())
    }

    fn portrait(_: String, person: String) -> Told<CoverImage> {
        told(library::<T>().portrait(&person))
    }
}

impl<T: Exports> Guest for T {
    fn contract_version() -> u32 {
        CONTRACT_VERSION
    }

    fn capabilities() -> Vec<Capability> {
        library::<T>().capabilities()
    }

    fn write_progress(_: String, book: String, position: ProgressLocator) -> Told<()> {
        told(library::<T>().write_progress(&book, &position))
    }

    fn changes(_: String, since: Option<String>) -> Told<ChangePage> {
        told(library::<T>().changes(since.as_deref()))
    }

    fn reading_lists(_: String) -> Told<Vec<ReadingList>> {
        told(library::<T>().reading_lists())
    }

    fn reading_list_items(_: String, list: String) -> Told<Vec<ListItem>> {
        told(library::<T>().reading_list_items(&list))
    }

    fn create_reading_list(_: String, title: String) -> Told<ReadingList> {
        told(library::<T>().create_reading_list(&title))
    }

    fn add_to_reading_list(_: String, list: String, series: String, book: Option<String>) -> Told<()> {
        told(library::<T>().add_to_reading_list(&list, &series, book.as_deref()))
    }

    fn remove_from_reading_list(_: String, list: String, item: String) -> Told<()> {
        told(library::<T>().remove_from_reading_list(&list, &item))
    }

    fn installation(_: String) -> Told<LibraryInstallation> {
        told(library::<T>().installation())
    }

    fn account(_: String) -> Told<LinkedAccount> {
        told(library::<T>().account())
    }

    fn libraries(_: String) -> Told<Vec<LibrarySection>> {
        told(library::<T>().libraries())
    }

    fn catalog(_: String, number: i32, size: i32) -> Told<CatalogPage> {
        told(library::<T>().catalog(Page { number, size }))
    }

    fn books(_: String, series: String) -> Told<Vec<BookListing>> {
        told(library::<T>().books(&series))
    }

    fn reading_order(_: String, series: String) -> Told<Vec<BookRef>> {
        told(library::<T>().reading_order(&series))
    }

    fn series(_: String, number: i32, size: i32, filter: Option<SeriesFilter>) -> Told<SeriesPage> {
        told(library::<T>().series(Page { number, size }, filter.as_ref()))
    }

    fn series_detail(_: String, series: String) -> Told<SeriesRef> {
        told(library::<T>().series_detail(&series))
    }

    fn series_metadata(_: String, series: String) -> Told<SeriesDescription> {
        told(library::<T>().series_metadata(&series))
    }

    fn search(_: String, query: String) -> Told<Vec<SeriesRef>> {
        told(library::<T>().search(&query))
    }

    fn authors(_: String) -> Told<Vec<Person>> {
        told(library::<T>().authors())
    }

    fn collections(_: String) -> Told<Vec<LibraryCollection>> {
        told(library::<T>().collections())
    }

    fn cover(_: String, series: String, book: Option<String>) -> Told<CoverImage> {
        told(library::<T>().cover(&series, book.as_deref()))
    }

    fn content(_: String, book: String, limit: i64) -> Told<ContentReceipt> {
        told(library::<T>().content(&book, limit))
    }

    fn progress(_: String, book: String) -> Told<Option<ProgressLocator>> {
        told(library::<T>().progress(&book))
    }
}
