#[cfg(test)]
mod stand_in;
mod wire;

use serde::de::DeserializeOwned;
use wordperch_plugin_library::service::{Request, at, encode};
use wordperch_plugin_library::{
    BookListing, BookRef, CatalogPage, ContentReceipt, CoverImage, Failure, Library, LibraryCollection,
    LibraryInstallation, LibrarySection, LinkedAccount, Page, Person, ProgressLocator, SeriesDescription, SeriesFilter,
    SeriesPage, SeriesRef,
};

#[derive(Default)]
struct HelloLibrary;

fn ask(path: &str) -> Request {
    at(format!("v1/{path}")).bearer()
}

fn one<T: DeserializeOwned, R: From<T>>(path: &str) -> Result<R, Failure> {
    ask(path).get::<T>().map(R::from)
}

fn list<T: DeserializeOwned, R: From<T>>(path: &str) -> Result<Vec<R>, Failure> {
    Ok(ask(path).get::<Vec<T>>()?.into_iter().map(R::from).collect())
}

impl Library for HelloLibrary {
    fn installation(&self) -> Result<LibraryInstallation, Failure> {
        one::<wire::Installation, _>("installation")
    }

    fn account(&self) -> Result<LinkedAccount, Failure> {
        one::<wire::Account, _>("account")
    }

    fn libraries(&self) -> Result<Vec<LibrarySection>, Failure> {
        list::<wire::Section, _>("sections")
    }

    fn catalog(&self, page: Page) -> Result<CatalogPage, Failure> {
        one::<wire::Catalog, _>(&format!("catalog?page={}&size={}", page.number, page.size))
    }

    fn books(&self, series: &str) -> Result<Vec<BookListing>, Failure> {
        list::<wire::Book, _>(&format!("series/{}/books", encode(series)))
    }

    fn reading_order(&self, series: &str) -> Result<Vec<BookRef>, Failure> {
        list::<wire::Titled, _>(&format!("series/{}/reading-order", encode(series)))
    }

    fn series(&self, page: Page, filter: Option<&SeriesFilter>) -> Result<SeriesPage, Failure> {
        let narrowed = match filter {
            Some(SeriesFilter::Author(id)) => format!("&author={}", encode(id)),
            Some(SeriesFilter::Collection(id)) => format!("&collection={}", encode(id)),
            None => String::new(),
        };
        one::<wire::Listed, _>(&format!("series?page={}&size={}{narrowed}", page.number, page.size))
    }

    fn series_detail(&self, series: &str) -> Result<SeriesRef, Failure> {
        one::<wire::Series, _>(&format!("series/{}", encode(series)))
    }

    fn series_metadata(&self, series: &str) -> Result<SeriesDescription, Failure> {
        one::<wire::Metadata, _>(&format!("series/{}/metadata", encode(series)))
    }

    fn search(&self, query: &str) -> Result<Vec<SeriesRef>, Failure> {
        list::<wire::Series, _>(&format!("search?q={}", encode(query)))
    }

    fn authors(&self) -> Result<Vec<Person>, Failure> {
        list::<wire::Author, _>("authors")
    }

    fn collections(&self) -> Result<Vec<LibraryCollection>, Failure> {
        list::<wire::Collection, _>("collections")
    }

    fn cover(&self, series: &str, book: Option<&str>) -> Result<CoverImage, Failure> {
        let book = book.map_or_else(String::new, |book| format!("?book={}", encode(book)));
        ask(&format!("series/{}/cover{book}", encode(series))).image()
    }

    fn content(&self, book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
        ask(&format!("books/{}/content", encode(book))).download(book, limit)
    }

    fn progress(&self, book: &str) -> Result<Option<ProgressLocator>, Failure> {
        let place: Option<wire::Place> = ask(&format!("books/{}/progress", encode(book))).get()?;
        Ok(place.map(ProgressLocator::from))
    }
}

wordperch_plugin_library::export!(HelloLibrary);

#[cfg(test)]
mod tests {
    use wordperch_plugin_library::contract::Scenario;
    use wordperch_plugin_library::test_host::LibraryHost;
    use wordperch_plugin_library::{Library, Page, SeriesFilter};

    use super::{HelloLibrary, stand_in};

    fn scenario() -> Scenario<HelloLibrary> {
        Scenario {
            host: LibraryHost::new(include_str!("../plugin.json"), stand_in::answer),
            owner: stand_in::OWNER,
            reader: stand_in::READER,
            series: "lantern keeper",
            book: "lantern-1",
            search: "Lantern & Keeper",
            hidden_series: "vault",
            hidden_book: "vault-1",
        }
    }

    wordperch_plugin_library::library_contract!(scenario);

    #[test]
    fn each_request_carries_the_readers_own_key() {
        let it = scenario();
        it.host.read(it.reader, Library::account).expect("an account");
        it.host.content(it.reader, it.book, i64::MAX).expect("a book");
        let asked = it.host.asked();
        assert_eq!(asked.len(), 2);
        assert!(asked.iter().all(|one| one.key == it.reader && one.bearer), "{asked:?}");
    }

    #[test]
    fn a_filter_narrows_the_series() {
        let it = scenario();
        let page = Page { number: 1, size: 10 };
        let by = |id: &str| {
            let filter = SeriesFilter::Author(id.to_owned());
            let found = it.host.read(it.owner, |library| library.series(page, Some(&filter)));
            found
                .expect("series")
                .rows
                .into_iter()
                .map(|row| row.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(by("ada"), ["lantern keeper"]);
        assert_eq!(by("bo"), ["vault"]);
    }
}
