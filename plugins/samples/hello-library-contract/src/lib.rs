mod provider;
#[path = "../../../sdk/rust/src/sha256.rs"]
pub mod sha256;
#[cfg(test)]
mod tests;

#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "library-plugin",
        path: "../../wit",
        default_bindings_module: "crate::bindings",
    });
}

use bindings::{exports, wordperch};
use exports::wordperch::plugin::library_provider::Guest;
use provider::{Failure, Provider, Upstream};
use serde_json::Value;
use wordperch::plugin::library_types::{
    BookListing, BookRef, CatalogPage, ContentReceipt, CoverImage, LibraryCollection, LibraryInstallation,
    LibrarySection, LinkedAccount, Person, ProgressLocator, SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};
use wordperch::plugin::library_types::{Capability, ChangePage, ListItem, ReadingList};
use wordperch::plugin::library_upstream;

struct Service;

impl Upstream for Service {
    fn upstream(&self, op: &str, input: &Value) -> Result<String, String> {
        library_upstream::upstream(op, &input.to_string())
    }

    fn read(&self, handle: i32, max: u32) -> Result<Vec<u8>, String> {
        library_upstream::read(handle, max)
    }

    fn sink(&self, bytes: &[u8]) -> Result<(), String> {
        library_upstream::sink(bytes)
    }
}

struct Component;

fn provider() -> Provider<Service> {
    Provider::new(Service)
}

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
        Err("upstream_unsupported".into())
    }
    fn reading_list_items(_: String, _: String) -> Result<Vec<ListItem>, Failure> {
        Err("upstream_unsupported".into())
    }
    fn create_reading_list(_: String, _: String) -> Result<ReadingList, Failure> {
        Err("upstream_unsupported".into())
    }
    fn add_to_reading_list(_: String, _: String, _: String, _: Option<String>) -> Result<(), Failure> {
        Err("upstream_unsupported".into())
    }
    fn remove_from_reading_list(_: String, _: String, _: String) -> Result<(), Failure> {
        Err("upstream_unsupported".into())
    }

    fn installation(link: String) -> Result<LibraryInstallation, Failure> {
        provider().installation(&link)
    }

    fn account(link: String) -> Result<LinkedAccount, Failure> {
        provider().account(&link)
    }

    fn libraries(link: String) -> Result<Vec<LibrarySection>, Failure> {
        provider().libraries(&link)
    }

    fn catalog(link: String, page: i32, size: i32) -> Result<CatalogPage, Failure> {
        provider().catalog(&link, page, size)
    }

    fn books(link: String, series: String) -> Result<Vec<BookListing>, Failure> {
        provider().books(&link, &series)
    }

    fn reading_order(link: String, series: String) -> Result<Vec<BookRef>, Failure> {
        provider().reading_order(&link, &series)
    }

    fn series(link: String, page: i32, size: i32, filter: Option<SeriesFilter>) -> Result<SeriesPage, Failure> {
        provider().series_page(&link, page, size, filter.as_ref())
    }

    fn series_detail(link: String, series: String) -> Result<SeriesRef, Failure> {
        provider().series_detail(&link, &series)
    }

    fn series_metadata(link: String, series: String) -> Result<SeriesDescription, Failure> {
        provider().series_metadata(&link, &series)
    }

    fn search(link: String, query: String) -> Result<Vec<SeriesRef>, Failure> {
        provider().search(&link, &query)
    }

    fn authors(link: String) -> Result<Vec<Person>, Failure> {
        provider().authors(&link)
    }

    fn collections(link: String) -> Result<Vec<LibraryCollection>, Failure> {
        provider().collections(&link)
    }

    fn cover(link: String, series: String, book: Option<String>) -> Result<CoverImage, Failure> {
        provider().cover(&link, &series, book.as_deref())
    }

    fn content(link: String, book: String, limit: i64) -> Result<ContentReceipt, Failure> {
        provider().content(&link, &book, limit)
    }

    fn progress(link: String, book: String) -> Result<Option<ProgressLocator>, Failure> {
        provider().progress(&link, &book)
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Component, bindings};

    bindings::export!(Component);
}
