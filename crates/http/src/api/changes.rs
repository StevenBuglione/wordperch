use std::cell::RefCell;
use std::future::Future;

use axum::http::{HeaderName, HeaderValue, Method};
use axum::response::Response;

pub(super) const CHANGED: HeaderName = HeaderName::from_static("wordperch-changed");

const QUIET: [&str; 6] = ["/preview", "/file", "/search", "/lookup", "/clock", "/offer"];
const OWN: [&str; 14] = [
    "me/helpers",
    "me/libraries/",
    "me/credentials/",
    "me/shelves",
    "me/books/",
    "me/up-next",
    "me/stats/",
    "me/preferences",
    "me/added-books",
    "me/import",
    "me/inbox/",
    "bookmarks/",
    "notes/",
    "loans/",
];
const OF_A_BOOK: [&str; 9] = [
    "bookmarks",
    "notes",
    "note-drafts",
    "loans",
    "own-cover",
    "drawn-cover",
    "details/",
    "read-to-place",
    "intelligence/save",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    Shelf,
    Place,
}

pub(super) fn made_by(method: &Method, path: &str) -> Option<Change> {
    if method.is_safe() {
        return None;
    }
    let (_, local) = path.split_once("/api/v2/")?;
    let local = local.strip_prefix("display/").unwrap_or(local);
    if let Some(edition) = local.strip_prefix("editions/") {
        return match edition.split_once('/')?.1 {
            "progress" | "chapters/complete" | "checkpoint-recovery/restore" => Some(Change::Place),
            rest if rest.starts_with("study-notes") => Some(Change::Shelf),
            _ => None,
        };
    }
    if local.starts_with("me/audiobooks/") {
        return local.ends_with("/place").then_some(Change::Place);
    }
    if QUIET.iter().any(|end| local.ends_with(end)) {
        return None;
    }
    let own = OWN.iter().any(|start| local.starts_with(start));
    let book = local
        .strip_prefix("books/")
        .and_then(|book| book.split_once('/'))
        .is_some_and(|(_, rest)| OF_A_BOOK.iter().any(|start| rest.starts_with(start)));
    (own || book).then_some(Change::Shelf)
}

tokio::task_local! {
    static BY: RefCell<Option<String>>;
}

pub(super) fn by(reader: &str) {
    let _outside_a_change = BY.try_with(|by| *by.borrow_mut() = Some(reader.to_owned()));
}

pub(super) async fn noted<T>(work: impl Future<Output = T>) -> (T, Option<String>) {
    BY.scope(RefCell::new(None), async {
        let done = work.await;
        (done, BY.with(RefCell::take))
    })
    .await
}

pub(super) fn told(reply: &mut Response, mark: &str) {
    if let Ok(mark) = HeaderValue::from_str(mark) {
        reply.headers_mut().insert(CHANGED, mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(method: &Method, local: &str) -> Option<Change> {
        made_by(method, &format!("/api/v2/{local}"))
    }

    #[test]
    fn what_other_open_pages_show_counts_as_a_change() {
        for local in [
            "me/shelves",
            "me/shelves/s1/books",
            "me/books/b1/marks",
            "me/books/b1/cover",
            "me/stats/finishes",
            "me/up-next",
            "me/libraries/north",
            "me/credentials/library-kavita",
            "me/helpers",
            "me/helpers/h1",
            "me/helpers/h1/press",
            "me/helpers/h1/runs/r1/undo",
            "display/me/helpers/h1/press",
            "books/b1/bookmarks",
            "books/b1/notes",
            "notes/n1/restore",
            "display/me/books/b1/marks",
            "display/me/shelves/s1/books",
            "display/books/b1/bookmarks",
        ] {
            assert_eq!(made(&Method::POST, local), Some(Change::Shelf), "{local}");
        }
        for local in [
            "editions/e1/progress",
            "display/editions/e1/progress",
            "me/audiobooks/a1/place",
            "display/me/audiobooks/a1/place",
        ] {
            assert_eq!(made(&Method::PUT, local), Some(Change::Place), "{local}");
        }
    }

    #[test]
    fn work_nobody_else_sees_is_no_change() {
        for local in [
            "display/state",
            "devices/d1/commands",
            "editions/e1/read-ranges",
            "me/shelves/preview",
            "me/helpers/preview",
            "me/helpers/clock",
            "me/helpers/offer",
            "me/added-books/a1/file",
            "me/speech/s1/readings",
            "books/b1/ask",
            "me/ai/threads",
        ] {
            assert_eq!(made(&Method::POST, local), None, "{local}");
        }
        assert_eq!(made(&Method::GET, "me/shelves"), None);
    }

    #[tokio::test]
    async fn a_change_is_noted_for_the_reader_who_made_it() {
        by("nobody listens outside a change");
        let (done, reader) = noted(async {
            by("ann");
            7
        })
        .await;
        assert_eq!((done, reader.as_deref()), (7, Some("ann")));
        assert_eq!(noted(async {}).await.1, None);
    }
}
