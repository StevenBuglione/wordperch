//! Open Library (#269): book details from openlibrary.org, as a WebAssembly component on the `wordperch-plugin` SDK.
//! It replaced the Kotlin plugin ([`OpenLibraryPlugin.kt`]), a JAR for Kotlin's plugin host until M10 retired both, and
//! it behaves as that one did:
//!
//! - a metadata source, `openlibrary` ("Open Library"), whose candidates feed a book's suggestions;
//! - a view, `book-facts`, on a book's Details: the first candidate's year, pages, subjects and link.
//!
//! Both ask the same search ([`search`]), with the same URL, and keep its answer in the plugin's storage for 30 days
//! under the same key and value Kotlin writes, so the cache rows carry over both ways. One thing is fixed by design:
//! Kotlin cached a `200` answer before reading it, so an answer that wasn't JSON broke that book's lookups for the
//! cache's 30 days. This plugin caches only an answer it could read, and fetches again in place of a cached one it
//! can't. `tests/fixtures/plugins/openlibrary/cases.json` holds Kotlin's answers for ten queries; `rust.json` beside it
//! records the one case that differs.
//!
//! [`OpenLibraryPlugin.kt`]: https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/open-library/src/main/kotlin/wordperch/plugins/openlibrary/OpenLibraryPlugin.kt

mod search;
#[cfg(test)]
mod tests;

use wordperch_plugin::{
    Access, BookQuery, Contributions, MetadataCandidate, Plugin, TextStyle, ViewNode, ViewRequest, ViewSlot,
};

/// The metadata source's id.
pub(crate) const SOURCE: &str = "openlibrary";
/// The view on a book's Details.
pub(crate) const BOOK_FACTS: &str = "book-facts";

#[derive(Default)]
struct OpenLibrary;

impl Plugin for OpenLibrary {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default().metadata_source(SOURCE, "Open Library").view(
            BOOK_FACTS,
            ViewSlot::BookDetail,
            Access::Reader,
            &[],
        ))
    }

    fn lookup(&self, source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        if source != SOURCE {
            return Ok(Vec::new());
        }
        search::search(&query)
    }

    /// The first candidate's facts for the book on screen, or nothing when Open Library has no match.
    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let Some(book) = request.book.filter(|_| view == BOOK_FACTS) else {
            return Ok(None);
        };
        Ok(search::search(&book)?.first().map(book_facts))
    }
}

wordperch_plugin::export!(OpenLibrary);

/// The view shown under a book's details: rows only for the facts Open Library has.
pub(crate) fn book_facts(found: &MetadataCandidate) -> ViewNode {
    let mut children = Vec::new();
    if let Some(year) = found.first_published_year {
        children.push(ViewNode::row("First published", year.to_string()));
    }
    if let Some(pages) = found.page_count {
        children.push(ViewNode::row("Pages", pages.to_string()));
    }
    if !found.subjects.is_empty() {
        children.push(ViewNode::chips(found.subjects.iter().take(6).cloned()));
    }
    if let Some(link) = &found.link {
        children.push(ViewNode::link("View on Open Library", link));
    }
    if children.is_empty() {
        children.push(ViewNode::styled_text(
            "Open Library has no further details for this book.",
            TextStyle::Secondary,
        ));
    }
    ViewNode::section("Open Library", children)
        .with_footnote("Suggested by openlibrary.org. Your library's details are unchanged.")
}
