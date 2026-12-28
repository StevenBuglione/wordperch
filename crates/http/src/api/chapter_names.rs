use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use wordperch_content::contents::Contents;
use wordperch_intelligence_api::rules::recap::{RecapBoundary, RecapScopes};
use wordperch_intelligence_api::tasks::model::{Message, Part};
use wordperch_library_api::bookmarks::Bookmark;
use wordperch_library_api::catalog::states::{CHAPTER_MIN_CHARS, States as _};
use wordperch_library_api::highlights::Highlight;
use wordperch_library_api::home::cinema::{Book, Home};
use wordperch_library_api::notebook::Entry;
use wordperch_library_api::notes::{Note, Notes as _, only_a_number};
use wordperch_reading_api::printed::Stretch;

use super::Api;
use super::catalog::Reader;
use super::prepare::contents::{self, Named, Place, Spot};
use crate::Services;

fn offset(offset: i32) -> usize {
    usize::try_from(offset).unwrap_or(0)
}

pub(super) async fn bookmarks<S: Services>(api: &Arc<Api<S>>, bookmarks: &mut [Bookmark]) {
    let place = |b: &Bookmark| Place {
        edition: b.edition.clone(),
        href: b.href.clone(),
        offset: offset(b.offset),
    };
    let named = contents::named(api, bookmarks.iter().map(|b| Some(place(b))).collect()).await;
    for (bookmark, named) in bookmarks.iter_mut().zip(named) {
        if named.printed() {
            bookmark.chapter = named.number;
        }
        bookmark.chapter_title = named.title;
    }
}

fn marked<'a>(edition: &'a str, href: Option<&'a str>) -> Option<Spot<'a>> {
    let (href, at) = href?.rsplit_once('#')?;
    Some(Spot {
        edition,
        href,
        offset: at.parse().ok()?,
    })
}

pub(super) async fn highlights<S: Services>(api: &Arc<Api<S>>, highlights: &mut [Highlight]) {
    let place = |h: &Highlight| marked(&h.edition, h.href.as_deref()).map(Place::from);
    let named = contents::named(api, highlights.iter().map(place).collect()).await;
    for (highlight, named) in highlights.iter_mut().zip(named) {
        if named.printed() {
            highlight.chapter = named.number;
        }
        highlight.chapter_title = named.title;
    }
}

pub(super) type Editions = HashMap<String, String>;

pub(super) fn editions<'a, S: Services>(
    db: &rusqlite::Connection,
    reader: &str,
    books: impl Iterator<Item = &'a String>,
) -> wordperch_store::Result<Editions> {
    let mut editions = Editions::new();
    for book in books {
        if !editions.contains_key(book)
            && let Some(edition) = S::LibraryNotes::edition_for(db, reader, book)?
        {
            editions.insert(book.clone(), edition);
        }
    }
    Ok(editions)
}

pub(super) async fn kept_notes<S: Services>(api: &Arc<Api<S>>, editions: &Editions, notes: &mut [Entry]) {
    let place = |note: &Entry| {
        let edition = editions.get(note.book_id.as_ref()?)?;
        marked(edition, note.href.as_deref()).map(Place::from)
    };
    let named = contents::named(api, notes.iter().map(place).collect()).await;
    for (note, named) in notes.iter_mut().zip(named) {
        note.chapter_title = named.title;
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NamedNote {
    #[serde(flatten)]
    note: Note,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter_title: Option<String>,
}

pub(super) async fn notes<S: Services>(api: &Arc<Api<S>>, editions: &Editions, notes: Vec<Note>) -> Vec<NamedNote> {
    let place = |note: &Note| {
        let here = note.placement.is_none().then(|| editions.get(&note.book_id))??;
        Some(Place {
            edition: here.clone(),
            href: note.href.clone(),
            offset: offset(note.start),
        })
    };
    let named = contents::named(api, notes.iter().map(place).collect()).await;
    let told = notes.into_iter().zip(named).map(|(note, named)| NamedNote {
        note,
        chapter_title: named.title,
    });
    told.collect()
}

pub(super) async fn citations<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str, messages: &mut [Message]) {
    let mut cited: Vec<_> = messages
        .iter_mut()
        .flat_map(|message| &mut message.parts)
        .filter_map(|part| {
            let Part::Citation {
                href: Some(href),
                start: Some(start),
                chapter_title,
                ..
            } = part
            else {
                return None;
            };
            Some((href.clone(), *start, chapter_title))
        })
        .collect();
    if cited.is_empty() {
        return;
    }
    let (reader, book) = (reader.to_owned(), book.to_owned());
    let edition = api.db(move |store| store.read(|db| Ok(S::LibraryNotes::edition_for(db, &reader, &book)?)));
    let Ok(Some(edition)) = edition.await else {
        return;
    };
    let place = |(href, start, _): &(String, i32, _)| {
        Some(Place {
            edition: edition.clone(),
            href: href.clone(),
            offset: offset(*start),
        })
    };
    let named = contents::named(api, cited.iter().map(place).collect()).await;
    for ((_, _, title), named) in cited.iter_mut().zip(named) {
        **title = named.title.filter(|title| !only_a_number(title));
    }
}

fn shown(home: &mut Home) -> impl Iterator<Item = &mut Book> {
    home.featured
        .iter_mut()
        .chain(&mut home.books)
        .chain(&mut home.reading)
        .chain(&mut home.up_next)
        .chain(home.shelves.iter_mut().flat_map(|shelf| &mut shelf.books))
}

fn seen(home: &Home) -> impl Iterator<Item = &Book> {
    home.featured
        .iter()
        .chain(&home.books)
        .chain(&home.reading)
        .chain(&home.up_next)
        .chain(home.shelves.iter().flat_map(|shelf| &shelf.books))
}

fn spots(home: &Home) -> Vec<Option<Spot<'_>>> {
    let older = home.highlight.iter();
    let older = older.map(|older| marked(&older.edition, older.href.as_deref()));
    seen(home).map(spot).chain(older).collect()
}

fn spot(book: &Book) -> Option<Spot<'_>> {
    Some(Spot {
        edition: book.edition_id.as_deref()?,
        href: book.section_href.as_deref().unwrap_or_default(),
        offset: offset(book.offset),
    })
}

pub(super) async fn home<S: Services>(api: &Arc<Api<S>>, home: &mut Home) {
    let recalled = contents::from_memory(api, &spots(home));
    let named = if let Some(named) = recalled {
        named
    } else {
        let places = spots(home).into_iter().map(|spot| spot.map(Place::from)).collect();
        contents::named(api, places).await
    };
    let mut found = named.into_iter();
    for (book, named) in shown(home).zip(&mut found) {
        tell(book, named);
    }
    if let (Some(featured), Some(passage)) = (&home.featured, &mut home.passage) {
        passage.chapter = featured.chapter;
    }
    if let (Some(older), Some(named)) = (&mut home.highlight, found.next()) {
        if named.printed() {
            older.chapter = named.number;
        }
        older.chapter_title = named.title;
    }
}

fn tell(book: &mut Book, named: Named) {
    if !named.printed() {
        book.chapter_title = named.title.filter(|_| book.chapter.is_some());
        return;
    }
    book.chapters = named.chapters;
    if book.section_href.is_none() {
        return;
    }
    book.chapter = named.number;
    book.chapter_title = named.title;
    book.chapter_words_left = named.words_left;
    let stopped = book.returning.as_mut().and_then(|returning| returning.stopped.as_mut());
    if let Some(stopped) = stopped {
        stopped.chapter = named.number;
    }
}

pub(super) async fn recap<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str, scopes: &mut RecapScopes) {
    if scopes.current.is_none() && scopes.since.is_none() {
        return;
    }
    let (principal, book) = (reader.grant.id.clone(), book.to_owned());
    let found = api
        .db(move |store| {
            store.read(|db| {
                let Some(edition) = S::LibraryNotes::edition_for(db, &principal, &book)? else {
                    return Ok(None);
                };
                let chapters: Vec<String> = S::LibraryCatalogStates::section_words(db, &edition)?
                    .into_iter()
                    .filter(|section| section.length >= CHAPTER_MIN_CHARS)
                    .map(|section| section.href)
                    .collect();
                Ok::<_, wordperch_store::Error>(Some((edition, chapters)))
            })
        })
        .await;
    let Ok(Some((edition, chapters))) = found else {
        return;
    };
    if scopes.numbered.is_none() {
        let printed = contents::printed(api, &edition).await;
        for boundary in [&mut scopes.current, &mut scopes.since].into_iter().flatten() {
            boundary.title = printed_title(&printed, boundary.to).or(boundary.title.take());
        }
        return;
    }
    let Some(contents) = contents::of_edition(api, &edition).await else {
        return;
    };
    for boundary in [&mut scopes.current, &mut scopes.since].into_iter().flatten() {
        name_boundary(&contents, &chapters, boundary);
    }
}

fn printed_title(printed: &[Stretch], number: i32) -> Option<String> {
    let closing = printed.iter().rfind(|one| one.number == Some(number))?;
    closing.title.clone().filter(|title| !only_a_number(title))
}

fn name_boundary(contents: &Contents, chapters: &[String], boundary: &mut RecapBoundary) {
    let closing = usize::try_from(boundary.to).ok().and_then(|to| to.checked_sub(1));
    let named = closing.and_then(|at| contents.name_of(chapters.get(at)?));
    if let Some(entry) = named {
        boundary.title = Some(entry.title.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::prepare::contents::tests::Prepared;
    use wordperch_intelligence_api::tasks::model::Role;
    use wordperch_intelligence_api::tasks::wire::{Mode, Wire as _};

    fn bookmark(edition: &str, href: &str, offset: i32) -> Bookmark {
        Bookmark {
            id: "mark".into(),
            book_id: "book".into(),
            href: href.into(),
            offset,
            excerpt: "words".into(),
            chapter: Some(2),
            created_at: 1,
            edition: edition.into(),
            chapter_title: None,
        }
    }

    #[tokio::test]
    async fn bookmarks_and_highlights_say_the_chapter_they_are_in() {
        let kept = Prepared::earlier("harbour-nav.epub").unwrap();
        contents::of_edition(&kept.server, &kept.edition).await.unwrap();
        let mut marks = [
            bookmark(&kept.edition, "text/ch-2-3.xhtml", 9000),
            bookmark("unknown", "text/ch-1.xhtml", 0),
        ];
        bookmarks(&kept.server, &mut marks).await;
        assert_eq!(marks[0].chapter_title.as_deref(), Some("The Tern"));
        assert_eq!(
            serde_json::to_value(&marks[0]).unwrap()["chapterTitle"],
            "The Tern",
            "sent beside the number"
        );
        assert!(!serde_json::to_string(&marks[1]).unwrap().contains("Title"));

        let mut found = [Highlight {
            id: "note".into(),
            book_id: "book".into(),
            book_title: "The Harbour Wall".into(),
            chapter: Some(1),
            href: Some("text/ch-1.xhtml#40".into()),
            quote: "gulls".into(),
            note: String::new(),
            tags: Vec::new(),
            created_at: 1,
            updated_at: 1,
            edition: kept.edition.clone(),
            chapter_title: None,
            place: (1, 40),
        }];
        highlights(&kept.server, &mut found).await;
        assert_eq!(found[0].chapter_title.as_deref(), Some("Salt & Rope"));
    }

    #[tokio::test]
    async fn a_mark_on_a_parts_own_page_says_the_part_and_not_the_chapter_after_it() {
        let kept = Prepared::earlier("harbour-nav.epub").unwrap();
        contents::of_edition(&kept.server, &kept.edition).await.unwrap();
        let mut marks = [
            bookmark(&kept.edition, "text/part-1.xhtml", 0),
            bookmark(&kept.edition, "text/ch-1.xhtml", 0),
        ];
        bookmarks(&kept.server, &mut marks).await;
        let titles = marks.map(|mark| mark.chapter_title);
        assert_eq!(
            titles,
            ["Part One: The Outer Wall", "Salt & Rope"].map(|title| Some(title.to_owned()))
        );
    }

    #[tokio::test]
    async fn kept_notes_say_the_chapter_they_are_in_unless_their_passage_is_elsewhere() {
        let kept = Prepared::earlier("harbour-nav.epub").unwrap();
        contents::of_edition(&kept.server, &kept.edition).await.unwrap();
        let note = |href: &str, placement: Option<&str>| Note {
            id: "note".into(),
            book_id: "book".into(),
            href: href.into(),
            start: 41,
            end: 44,
            quote: "gulls".into(),
            body: String::new(),
            chapter: None,
            created_at: 1,
            updated_at: 1,
            placement: placement.map(str::to_owned),
            revision: 1,
            author: None,
        };
        let own = [
            note("text/ch-1.xhtml", None),
            note("text/part-1.xhtml", None),
            note("text/ch-1.xhtml", Some("review")),
        ];
        let expected = [Some("Salt & Rope"), Some("Part One: The Outer Wall"), None];
        let editions = Editions::from([("book".to_owned(), kept.edition.clone())]);
        let mut entries = own
            .clone()
            .map(|note| Entry::own(note, "The Harbour Wall".into(), None));
        kept_notes(&kept.server, &editions, &mut entries).await;
        assert_eq!(entries.each_ref().map(|entry| entry.chapter_title.as_deref()), expected);
        let told = serde_json::to_value(notes(&kept.server, &editions, own.to_vec()).await).unwrap();
        let titles = [0, 1, 2].map(|at| told[at]["chapterTitle"].as_str());
        assert_eq!((titles, &told[0]["bookId"]), (expected, &"book".into()));
        assert_eq!(told[0]["chapter"], serde_json::Value::Null);
        let unknown = notes(&kept.server, &Editions::new(), own.to_vec()).await;
        assert!(unknown.iter().all(|note| note.chapter_title.is_none()));
    }

    fn cited(href: Option<&str>, chapter: Option<i32>) -> Part {
        Part::Citation {
            label: "From the book".into(),
            chapter,
            chapter_title: None,
            quote: Some("gulls".into()),
            before: None,
            after: None,
            href: href.map(str::to_owned),
            start: href.map(|_| 40),
            end: href.map(|_| 45),
            n: Some(1),
            origin: None,
            thread: None,
            message_id: None,
            page: None,
            block: None,
            book: None,
        }
    }

    #[tokio::test]
    async fn a_citation_says_the_chapter_it_is_in() {
        let kept = Prepared::earlier("harbour-nav.epub").unwrap();
        contents::of_edition(&kept.server, &kept.edition).await.unwrap();
        let mut messages = [Message {
            id: "m".into(),
            thread: "t".into(),
            role: Role::Assistant,
            parts: vec![
                Part::Text { text: "Gulls.".into() },
                cited(Some("text/ch-1.xhtml"), Some(1)),
                cited(Some("text/gone.xhtml"), None),
                cited(None, None),
            ],
            context: Vec::new(),
            task: None,
            provider: None,
            sent: None,
            elapsed_ms: None,
            scope: None,
            created_at: 1,
        }];
        citations(&kept.server, "reader", "book", &mut messages).await;
        let sent: Vec<_> = messages[0]
            .parts
            .iter()
            .map(|part| part.wire(Mode::Full)["chapterTitle"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(sent, [None, Some("Salt & Rope".to_owned()), None, None]);
    }

    #[tokio::test]
    async fn a_recap_uses_the_name_of_its_closing_chapter() {
        let kept = Prepared::earlier("harbour-nav.epub").unwrap();
        let contents = contents::of_edition(&kept.server, &kept.edition).await.unwrap();
        let chapters = ["text/ch-1.xhtml", "text/ch-4b.xhtml"].map(str::to_owned);
        let mut named = RecapBoundary {
            from: 1,
            to: 1,
            title: None,
        };
        name_boundary(&contents, &chapters, &mut named);
        assert_eq!(named.title.as_deref(), Some("Salt & Rope"));
        let mut guessed = RecapBoundary {
            from: 1,
            to: 2,
            title: Some("From the text".into()),
        };
        name_boundary(&contents, &chapters, &mut guessed);
        assert_eq!(guessed.title.as_deref(), Some("From the text"));
    }

    fn seventh() -> Book {
        let mut book = Book::cinema("book", "The Harbour Wall", "Home", None, String::new());
        book.section_href = Some("text/ch-7.xhtml".into());
        book.chapter = Some(7);
        book.chapters = Some(17);
        book.chapter_words_left = Some(9_000);
        book
    }

    #[test]
    fn home_says_the_printed_chapter_and_its_words() {
        let printed = |number, title: &str| Named {
            title: Some(title.into()),
            number,
            words_left: Some(1_200),
            chapters: Some(61),
        };
        let mut book = seventh();
        tell(&mut book, printed(Some(24), "CHAPTER XXIV."));
        assert_eq!((book.chapter, book.chapters), (Some(24), Some(61)));
        assert_eq!(book.chapter_words_left, Some(1_200));
        assert_eq!(book.chapter_title.as_deref(), Some("CHAPTER XXIV."));

        let mut book = seventh();
        tell(&mut book, printed(None, "Interlude"));
        assert_eq!((book.chapter, book.chapter_title.as_deref()), (None, Some("Interlude")));

        let mut book = seventh();
        let plain = Named {
            title: Some("The Tern".into()),
            ..Named::default()
        };
        tell(&mut book, plain);
        assert_eq!((book.chapter, book.chapters), (Some(7), Some(17)));
        assert_eq!(book.chapter_title.as_deref(), Some("The Tern"));

        let mut unread = Book::cinema("book", "The Harbour Wall", "Home", None, String::new());
        tell(&mut unread, printed(None, ""));
        assert_eq!((unread.chapter, unread.chapters), (None, Some(61)));
        assert_eq!(unread.chapter_title, None);
    }
}
