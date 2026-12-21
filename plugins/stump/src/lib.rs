mod catalog;
mod media;
mod service;
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "library-plugin",
        path: "../wit",
        default_bindings_module: "crate::bindings",
    });
}

use bindings::{exports, wordperch};
use exports::wordperch::plugin::library_provider::Guest;
use wordperch::plugin::library_types::{
    BookListing, BookRef, Capability, CatalogPage, ChangePage, ContentReceipt, CoverImage, Failure, LibraryCollection,
    LibraryInstallation, LibrarySection, LinkedAccount, ListItem, Person, ProgressLocator, ReadingList,
    SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};
struct Component;
const CONTRACT: &str = "upstream_contract";
const MISSING: &str = "upstream_not_found";
const UNSUPPORTED: &str = "upstream_unsupported";
impl Guest for Component {
    fn contract_version() -> u32 {
        1
    }
    fn capabilities() -> Vec<Capability> {
        Vec::new()
    }
    fn write_progress(_: String, _: String, _: ProgressLocator) -> Result<(), Failure> {
        Err("upstream_unsupported".into())
    }
    fn changes(_: String, _: Option<String>) -> Result<ChangePage, Failure> {
        Err("upstream_unsupported".into())
    }
    fn reading_lists(_: String) -> Result<Vec<ReadingList>, Failure> {
        Err(UNSUPPORTED.into())
    }
    fn reading_list_items(_: String, _: String) -> Result<Vec<ListItem>, Failure> {
        Err(UNSUPPORTED.into())
    }
    fn create_reading_list(_: String, _: String) -> Result<ReadingList, Failure> {
        Err(UNSUPPORTED.into())
    }
    fn add_to_reading_list(_: String, _: String, _: String, _: Option<String>) -> Result<(), Failure> {
        Err(UNSUPPORTED.into())
    }
    fn remove_from_reading_list(_: String, _: String, _: String) -> Result<(), Failure> {
        Err(UNSUPPORTED.into())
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
        media::books(&series)
    }

    fn reading_order(_: String, series: String) -> Result<Vec<BookRef>, Failure> {
        media::reading_order(&series)
    }

    fn series(_: String, page: i32, size: i32, filter: Option<SeriesFilter>) -> Result<SeriesPage, Failure> {
        catalog::series_page(page, size, filter.as_ref())
    }

    fn series_detail(_: String, series: String) -> Result<SeriesRef, Failure> {
        catalog::series_detail(&series)
    }

    fn series_metadata(_: String, series: String) -> Result<SeriesDescription, Failure> {
        catalog::series_metadata(&series)
    }

    fn search(_: String, query: String) -> Result<Vec<SeriesRef>, Failure> {
        catalog::search(&query)
    }

    fn authors(_: String) -> Result<Vec<Person>, Failure> {
        catalog::authors()
    }

    fn collections(_: String) -> Result<Vec<LibraryCollection>, Failure> {
        catalog::collections()
    }

    fn cover(_: String, series: String, book: Option<String>) -> Result<CoverImage, Failure> {
        media::cover(&series, book.as_deref())
    }

    fn content(_: String, book: String, limit: i64) -> Result<ContentReceipt, Failure> {
        media::content(&book, limit)
    }

    fn progress(_: String, book: String) -> Result<Option<ProgressLocator>, Failure> {
        media::progress(&book)
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Component, bindings};

    bindings::export!(Component);
}
