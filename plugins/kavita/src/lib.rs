mod browse;
mod catalog;
mod lists;
mod service;
mod time;
mod title;
mod volumes;
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "library-people-plugin",
        path: "../wit",
        default_bindings_module: "crate::bindings",
    });
}

use bindings::{exports, wordperch};
use exports::wordperch::plugin::library_people::{Guest as People, PersonDetail};
use exports::wordperch::plugin::library_provider::Guest;
use wordperch::plugin::library_types::{
    BookListing, BookRef, Capability, CatalogPage, ChangePage, ContentReceipt, CoverImage, Failure, LibraryCollection,
    LibraryInstallation, LibrarySection, LinkedAccount, ListItem, Person, ProgressLocator, ReadingList,
    SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};
struct Component;
const CONTRACT: &str = "upstream_contract";
const VERSION: &str = "0.9.1.4";
fn is_text_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1C}'..='\u{1F}')
}
impl Guest for Component {
    fn contract_version() -> u32 {
        1
    }
    fn capabilities() -> Vec<Capability> {
        vec![Capability::ReadingLists]
    }
    fn write_progress(_: String, _: String, _: ProgressLocator) -> Result<(), Failure> {
        Err("upstream_unsupported".into())
    }
    fn changes(_: String, _: Option<String>) -> Result<ChangePage, Failure> {
        Err("upstream_unsupported".into())
    }
    fn reading_lists(_: String) -> Result<Vec<ReadingList>, Failure> {
        lists::all()
    }
    fn reading_list_items(_: String, list: String) -> Result<Vec<ListItem>, Failure> {
        lists::items(&list)
    }
    fn create_reading_list(_: String, title: String) -> Result<ReadingList, Failure> {
        lists::create(&title)
    }
    fn add_to_reading_list(_: String, list: String, series: String, chapter: Option<String>) -> Result<(), Failure> {
        lists::add(&list, &series, chapter.as_deref())
    }
    fn remove_from_reading_list(_: String, list: String, item: String) -> Result<(), Failure> {
        lists::remove(&list, &item)
    }
    fn installation(_: String) -> Result<LibraryInstallation, Failure> {
        catalog::installation()
    }

    fn account(_: String) -> Result<LinkedAccount, Failure> {
        catalog::account()
    }

    fn libraries(_: String) -> Result<Vec<LibrarySection>, Failure> {
        catalog::libraries()
    }

    fn catalog(_: String, page: i32, size: i32) -> Result<CatalogPage, Failure> {
        catalog::catalog(page, size)
    }

    fn books(_: String, series: String) -> Result<Vec<BookListing>, Failure> {
        catalog::books(&series)
    }

    fn reading_order(_: String, series: String) -> Result<Vec<BookRef>, Failure> {
        volumes::reading_order(&series)
    }

    fn series(_: String, page: i32, size: i32, filter: Option<SeriesFilter>) -> Result<SeriesPage, Failure> {
        browse::series_page(page, size, filter.as_ref())
    }

    fn series_detail(_: String, series: String) -> Result<SeriesRef, Failure> {
        catalog::series_detail(&series)
    }

    fn series_metadata(_: String, series: String) -> Result<SeriesDescription, Failure> {
        browse::series_metadata(&series)
    }

    fn search(_: String, query: String) -> Result<Vec<SeriesRef>, Failure> {
        browse::search(&query)
    }

    fn authors(_: String) -> Result<Vec<Person>, Failure> {
        browse::authors()
    }

    fn collections(_: String) -> Result<Vec<LibraryCollection>, Failure> {
        browse::collections()
    }

    fn cover(_: String, series: String, book: Option<String>) -> Result<CoverImage, Failure> {
        service::cover(&series, book.as_deref())
    }

    fn content(_: String, book: String, limit: i64) -> Result<ContentReceipt, Failure> {
        service::content(&book, limit)
    }

    fn progress(_: String, book: String) -> Result<Option<ProgressLocator>, Failure> {
        browse::progress(&book)
    }
}

impl People for Component {
    fn people(_: String) -> Result<Vec<PersonDetail>, Failure> {
        browse::people()
    }

    fn portrait(_: String, person: String) -> Result<CoverImage, Failure> {
        service::portrait(&person)
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Component, bindings};

    bindings::export!(Component);
}
