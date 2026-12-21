use super::{Checked, Scenario, answered, fails, wrong};
use crate::test_host::Fault;
use crate::{Capability, Failure, Library, Page};
use wordperch_plugin::sha256;

const LARGEST_COVER: usize = 2 * 1024 * 1024;
const MISSING: &str = "no-such-book";

pub fn covers_are_images<L: Library + Default>(it: &Scenario<L>) -> Checked {
    for book in [None, Some(it.book)] {
        let cover = answered(
            "cover()",
            it.host.read(it.reader, |library| library.cover(it.series, book)),
        )?;
        let image = matches!(
            cover.type_.as_str(),
            "image/jpeg" | "image/png" | "image/webp" | "image/gif"
        );
        if !image || cover.bytes.is_empty() || cover.bytes.len() > LARGEST_COVER {
            return wrong(
                &format!("cover() returned {} bytes of '{}'", cover.bytes.len(), cover.type_),
                "Return a JPEG, PNG, WebP or GIF of at most 2 MiB. service::at(path).image() does this.",
            );
        }
    }
    Ok(())
}

pub fn a_book_arrives_whole<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let (receipt, received) = answered("content()", it.host.content(it.reader, it.book, i64::MAX))?;
    let whole = usize::try_from(receipt.bytes).is_ok_and(|bytes| bytes == received.len());
    if !whole || receipt.sha256 != sha256::hex(&received) {
        return wrong(
            "content() returned a receipt that doesn't match the file the reader got",
            "Return the receipt from service::at(path).download(book, limit) as it is.",
        );
    }
    Ok(())
}

pub fn a_book_that_cannot_be_sent_says_why<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let fix = "Return what service::at(path).download(book, limit) returns. It already picks the right failure.";
    fails(
        "content() of a book over the limit",
        Failure::TooLarge,
        &it.host.content(it.reader, it.book, 1),
        fix,
    )?;
    fails(
        "content() of a book that isn't there",
        Failure::BookNotFound,
        &it.host.content(it.reader, MISSING, i64::MAX),
        fix,
    )
}

pub fn a_saved_place_names_its_book<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let place = answered(
        "progress()",
        it.host.read(it.reader, |library| library.progress(it.book)),
    )?;
    let Some(place) = place else { return Ok(()) };
    if place.book != it.book {
        return wrong(
            &format!(
                "progress() for the book '{}' returned a place in '{}'",
                it.book, place.book
            ),
            "Set book to the id WordPerch asked about.",
        );
    }
    if place.fraction.is_some_and(|fraction| !(0.0..=1.0).contains(&fraction)) {
        return wrong(
            "progress() returned a fraction outside 0 to 1",
            "Divide a percentage by 100.",
        );
    }
    Ok(())
}

pub fn a_library_that_is_down_is_unavailable<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let fix = "Pass the failure on. An empty answer makes WordPerch think the books are gone.";
    let page = Page { number: 1, size: 10 };
    it.host.set_fault(Some(Fault::Answers(503)));
    let host = &it.host;
    let down = Failure::Unavailable;
    fails(
        "account() while the library is down",
        down,
        &host.read(it.reader, Library::account),
        fix,
    )?;
    fails(
        "catalog() while the library is down",
        down,
        &host.read(it.reader, |library| library.catalog(page)),
        fix,
    )?;
    fails(
        "books() while the library is down",
        down,
        &host.read(it.reader, |library| library.books(it.series)),
        fix,
    )?;
    fails(
        "content() while the library is down",
        down,
        &host.content(it.reader, it.book, i64::MAX),
        fix,
    )?;
    host.set_fault(Some(Fault::RefusesDownloads(403)));
    fails(
        "content() of a book the account may not download",
        Failure::DownloadDenied,
        &host.content(it.reader, it.book, i64::MAX),
        "Return what service::at(path).download(book, limit) returns. It already picks the right failure.",
    )
}

pub fn an_answer_it_cannot_read_is_a_failure<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let fix = "Make the fields WordPerch needs required, so an answer without them fails instead of looking empty.";
    let page = Page { number: 1, size: 10 };
    it.host.set_fault(Some(Fault::Nonsense));
    let host = &it.host;
    fails(
        "account(), when the service answers {},",
        Failure::Contract,
        &host.read(it.reader, Library::account),
        fix,
    )?;
    fails(
        "catalog(), when the service answers {},",
        Failure::Contract,
        &host.read(it.reader, |library| library.catalog(page)),
        fix,
    )
}

pub fn optional_parts_match_what_is_offered<L: Library + Default>(it: &Scenario<L>) -> Checked {
    let host = &it.host;
    let offered = host.read(it.owner, Library::capabilities);
    let changes = host.read(it.owner, |library| library.changes(None));
    let lists = host.read(it.owner, Library::reading_lists);
    for (capability, failure) in [
        (Capability::Changes, changes.as_ref().err()),
        (Capability::ReadingLists, lists.as_ref().err()),
    ] {
        let declared = offered.contains(&capability);
        match failure {
            Some(failure) if declared => {
                return wrong(
                    &format!("the plugin offers {capability:?}, but the call failed with {failure}"),
                    "Finish that part of the library, or take it out of capabilities().",
                );
            }
            None if !declared => {
                return wrong(
                    &format!("the plugin can do {capability:?}, but WordPerch never asks for it"),
                    &format!("Add Capability::{capability:?} to capabilities()."),
                );
            }
            Some(_) | None => {}
        }
    }
    if changes.is_ok_and(|page| page.cursor.is_empty()) {
        return wrong(
            "changes() returned no cursor, so WordPerch can't ask what changed next",
            "Return a cursor the service accepts as since.",
        );
    }
    if offered.contains(&Capability::ProgressWrite) && !host.manifest().asks("library:write") {
        return wrong(
            "the plugin offers to save reading places, but plugin.json doesn't ask to change the library",
            r#"Add "library:write" to the permissions in plugin.json."#,
        );
    }
    let twice = offered
        .iter()
        .enumerate()
        .any(|(index, one)| offered.iter().skip(index + 1).any(|other| other == one));
    if twice {
        return wrong(
            "capabilities() lists the same thing twice, and WordPerch refuses the library",
            "List each capability once.",
        );
    }
    Ok(())
}
