//! Hello Library's library provider (#269), Kotlin's `HelloLibraryProvider` as a component of the test-only
//! `library-plugin` world in `plugins/wit/library-provider.wit`. It is the #94 spike's guest
//! (`plugins/wasm-samples/hello-library/guest`) with its JSON ABI replaced by the world's typed records, so the library
//! contract kit can run it the way it runs Kavita. The server opens no library from a plugin yet (#209), so nothing
//! installs this: the plugin owners install is `hello-library`, beside it.
//!
//! It reaches nothing but the world's three imports: the library service (`upstream`, JSON questions and answers),
//! reading a book file the service handed over, and writing to the reader's sink.

mod provider;
#[allow(
    dead_code,
    unreachable_pub,
    reason = "the SDK's digest, shared by source: this world can't link the SDK"
)]
#[path = "../../../sdk/rust/src/sha256.rs"]
mod sha256;
#[cfg(test)]
mod tests;

wit_bindgen::generate!({
    world: "library-plugin",
    path: "../../wit",
});

use exports::wordperch::plugin::library_provider::Guest;
use provider::{Failure, Provider, Upstream};
use serde_json::Value;
use wordperch::plugin::library_types::{
    BookListing, BookRef, CatalogPage, ContentReceipt, CoverImage, LibraryCollection, LibraryInstallation,
    LibrarySection, LinkedAccount, Person, ProgressLocator, SeriesDescription, SeriesFilter, SeriesPage, SeriesRef,
};
use wordperch::plugin::library_upstream;

/// The host's library service, through the world's imports.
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

export!(Component);
