//! Open Library (#269): book details from openlibrary.org, as a WebAssembly component on the `wordperch-plugin` SDK.
//! It needs `library:read`, `network:openlibrary.org` and `storage` (see `plugin.json`), and contributes two
//! things:
//!
//! - a metadata source, `openlibrary` ("Open Library"), whose candidates feed a book's suggestions;
//! - a view, `book-facts`, on a book's Details: the first candidate's year, pages, subjects and link.
//!
//! Both ask the same search ([`search`]) and keep its answer in the plugin's storage for 30 days under a fixed key and
//! value layout, so cache rows already stored are read as they are. It caches only an answer it could read, so an
//! answer that isn't JSON can't break that book's lookups for the cache's 30 days, and it fetches again in place of a
//! cached one it can't read. `tests/fixtures/plugins/openlibrary/cases.json` holds the recorded answers for ten
//! queries; `rust.json` beside it records the one case this plugin answers differently by design.
//!
//! The search, its cache and its parsing are in [`search`]; the `book-facts` view is built here, from the
//! first candidate.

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
