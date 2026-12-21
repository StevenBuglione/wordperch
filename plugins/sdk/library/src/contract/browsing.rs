use std::collections::BTreeSet;

use super::{Checked, Finding, Scenario, UNKNOWN_KEY, answered, fails, wrong};
use crate::manifest::declared::LIBRARY;
use crate::{Failure, Library, Page, SeriesFilter, SeriesListing};

const MOST_PAGES: i32 = 1000;
const WHOLE: Page = Page { number: 1, size: 500 };

fn catalog<L: Library + Default>(it: &Scenario<L>, key: &str, size: i32) -> Result<Vec<SeriesListing>, Finding> {
    let mut rows = Vec::new();
    for number in 1..=MOST_PAGES {
        let page = answered(
            "catalog()",
            it.host.read(key, |library| library.catalog(Page { number, size })),
        )?;
        if page.rows.len() > usize::try_from(size).unwrap_or_default() {
            return wrong(
                &format!("catalog() returned {} rows for a page of {size}", page.rows.len()),
                "Ask the service for the page and size WordPerch gives.",
            );
        }
        rows.extend(page.rows);
        if !page.has_more {
            return Ok(rows);
        }
    }
    wrong(
        "catalog() always says there is another page",
        "Set has_more to false on the last page. Pages count from 1.",
    )
}

fn ids(rows: &[SeriesListing]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

pub fn the_manifest_declares_it<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let manifest = it.host.manifest();
    if !manifest.provides.iter().any(|one| one.contract == LIBRARY) {
        return wrong(
            "plugin.json doesn't say the plugin is a library",
            r#"Add "provides": [{ "contract": "library", "version": 1 }] to plugin.json."#,
        );
    }
    if !manifest.asks("library:provide") {
        return wrong(
            "plugin.json doesn't ask to provide a library, so WordPerch never connects it",
            r#"Add "library:provide" to the permissions in plugin.json."#,
        );
    }
    Ok(())
}

pub fn each_key_is_its_own_account<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let account = |key| answered("account()", it.host.read(key, Library::account));
    let (owner, reader) = (account(it.owner)?, account(it.reader)?);
    if owner.id.is_empty() || reader.id.is_empty() {
        return wrong(
            "account() returned an account without an id",
            "Return the id the service gives the account. It must stay the same for the account's whole life.",
        );
    }
    if owner.id == reader.id {
        return wrong(
            &format!("two different keys are the same account, '{}'", owner.id),
            "Ask the service who the key belongs to on every call. Never remember an earlier answer.",
        );
    }
    Ok(())
}

pub fn an_unknown_key_is_rejected<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let fix = "Ask the service on every call and pass its failure on. Don't turn a failure into an empty list.";
    let host = &it.host;
    let rejected = Failure::KeyRejected;
    fails(
        "account() with an unknown key",
        rejected,
        &host.read(UNKNOWN_KEY, Library::account),
        fix,
    )?;
    fails(
        "libraries() with an unknown key",
        rejected,
        &host.read(UNKNOWN_KEY, Library::libraries),
        fix,
    )?;
    fails(
        "catalog() with an unknown key",
        rejected,
        &host.read(UNKNOWN_KEY, |library| library.catalog(WHOLE)),
        fix,
    )?;
    fails(
        "search() with an unknown key",
        rejected,
        &host.read(UNKNOWN_KEY, |library| library.search(it.search)),
        fix,
    )
}

pub fn only_an_administrator_learns_which_library_this_is<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let installation = |key| answered("installation()", it.host.read(key, Library::installation));
    let owner = installation(it.owner)?;
    if !owner.administrator || owner.install_id.as_deref().is_none_or(str::is_empty) {
        return wrong(
            "installation() doesn't show the owner's key as an administrator with an install_id",
            "Set administrator from the account's role, and install_id to an id the library keeps for good.",
        );
    }
    let reader = installation(it.reader)?;
    if reader.administrator || reader.install_id.is_some() {
        return wrong(
            "installation() gives an ordinary reader the administrator's view",
            "Return administrator: false and install_id: None for an account that doesn't run the library.",
        );
    }
    Ok(())
}

pub fn the_catalog_lists_every_series_once<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let sections = answered("libraries()", it.host.read(it.owner, Library::libraries))?;
    let single = catalog(it, it.owner, 1)?;
    let distinct: BTreeSet<&str> = ids(&single).into_iter().collect();
    if distinct.len() != single.len() {
        return wrong(
            "catalog() lists a series on two pages",
            "Sort by something that never ties, such as the date added and then the id.",
        );
    }
    let whole = catalog(it, it.owner, WHOLE.size)?;
    if ids(&whole) != ids(&single) {
        return wrong(
            "catalog() lists different series, or another order, when the page size changes",
            "Keep one order for every page and size.",
        );
    }
    for wanted in [it.series, it.hidden_series] {
        if !distinct.contains(wanted) {
            return wrong(
                &format!("catalog() leaves out the series '{wanted}' for the owner"),
                "List every series the account can see.",
            );
        }
    }
    for row in &whole {
        if row.revision.is_empty() {
            return wrong(
                &format!(
                    "the series '{}' has no revision, so WordPerch never notices a change",
                    row.id
                ),
                "Return text that changes whenever the series or its books change, such as its last-modified date.",
            );
        }
        if !sections.iter().any(|section| section.id == row.section) {
            return wrong(
                &format!(
                    "the series '{}' is in the section '{}', which libraries() doesn't list",
                    row.id, row.section
                ),
                "Use the same section ids in libraries() and catalog().",
            );
        }
    }
    Ok(())
}

pub fn books_are_listed_in_reading_order<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let books = answered("books()", it.host.read(it.reader, |library| library.books(it.series)))?;
    let Some(book) = books.iter().find(|book| book.id == it.book) else {
        return wrong(
            &format!("books() leaves out the book '{}'", it.book),
            "List every book in the series.",
        );
    };
    if !book.formats.iter().any(|format| format == ".epub") {
        return wrong(
            &format!(
                "the book '{}' isn't offered as .epub, so WordPerch can't open it",
                it.book
            ),
            r#"Put each file's extension in formats, with its dot: ".epub"."#,
        );
    }
    let order = answered(
        "reading_order()",
        it.host.read(it.reader, |library| library.reading_order(it.series)),
    )?;
    if !order.iter().map(|one| &one.id).eq(books.iter().map(|one| &one.id)) {
        return wrong(
            "books() and reading_order() disagree",
            "Return the same books in the same order from both, or remove your reading_order().",
        );
    }
    Ok(())
}

pub fn what_a_reader_cannot_see_is_not_found<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let host = &it.host;
    let fix = "Ask the service with the reader's own key and pass its answer on. An item they can't see is not found.";
    answered(
        "series_detail() of the hidden series, for the owner,",
        host.read(it.owner, |library| library.series_detail(it.hidden_series)),
    )?;
    let hidden = "of a series the reader can't see";
    let missing = Failure::NotFound;
    let detail = host.read(it.reader, |library| library.series_detail(it.hidden_series));
    fails(&format!("series_detail() {hidden}"), missing, &detail, fix)?;
    let books = host.read(it.reader, |library| library.books(it.hidden_series));
    fails(&format!("books() {hidden}"), missing, &books, fix)?;
    let content = host.content(it.reader, it.hidden_book, i64::MAX);
    fails(
        "content() of a book the reader can't see",
        Failure::BookNotFound,
        &content,
        fix,
    )?;
    if ids(&catalog(it, it.reader, WHOLE.size)?).contains(&it.hidden_series) {
        return wrong("catalog() shows a reader a series they can't see", fix);
    }
    Ok(())
}

pub fn series_can_be_searched_and_narrowed<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let host = &it.host;
    let found = answered("search()", host.read(it.reader, |library| library.search(it.search)))?;
    if !found.iter().any(|one| one.id == it.series) {
        return wrong(
            &format!("search() for '{}' doesn't find the series '{}'", it.search, it.series),
            "Search titles, and encode the words with service::encode.",
        );
    }
    let list = |filter: Option<&SeriesFilter>| {
        let page = host.read(it.reader, |library| library.series(WHOLE, filter));
        answered("series()", page).map(|page| page.rows.into_iter().map(|row| row.id).collect::<BTreeSet<_>>())
    };
    let all = list(None)?;
    if !all.contains(it.series) || all.contains(it.hidden_series) {
        return wrong(
            "series() doesn't list exactly what the reader can see",
            "Ask the service with the reader's own key and return every series it gives.",
        );
    }
    let authors = answered("authors()", host.read(it.reader, Library::authors))?;
    let collections = answered("collections()", host.read(it.reader, Library::collections))?;
    let by_author = authors.into_iter().map(|one| SeriesFilter::Author(one.id));
    let in_collection = collections.into_iter().map(|one| SeriesFilter::Collection(one.id));
    for filter in by_author.chain(in_collection) {
        if !list(Some(&filter))?.is_subset(&all) {
            return wrong(
                &format!("series() narrowed to {filter:?} shows series the reader can't see"),
                "Send the filter to the service with the reader's own key.",
            );
        }
    }
    answered(
        "series_metadata()",
        host.read(it.reader, |library| library.series_metadata(it.series)),
    )?;
    Ok(())
}
