mod people;
mod search;
#[cfg(test)]
mod tests;

use wordperch_plugin::{
    Access, BookQuery, Contributions, MetadataCandidate, Plugin, TextStyle, ViewNode, ViewRequest, ViewSlot,
};

pub(crate) const SOURCE: &str = "openlibrary";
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

    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let Some(book) = request.book.filter(|_| view == BOOK_FACTS) else {
            return Ok(None);
        };
        Ok(search::search(&book)?.first().map(book_facts))
    }
}

wordperch_plugin::export!(OpenLibrary, facts);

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
