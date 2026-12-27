use wordperch_content::contents::PageMark;
use wordperch_intelligence_api::rules::numbers::RULE;
use wordperch_library_api::catalog::states::States as _;
use wordperch_reading_api::printed::{Printed as _, Stretch, chapters_are_printed};

use super::super::numbers::next;
use super::{Contents, Prepared, keep, of_edition};

type Printed = <crate::Tested as crate::Services>::ReadingPrinted;

pub(super) fn marked(book: &Prepared, at: &[(usize, usize)], titles: &[&str]) -> (String, String) {
    let mut select = book
        .db
        .prepare("SELECT href FROM reading_resource ORDER BY rowid")
        .unwrap();
    let hrefs: Vec<String> = select
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let [first, second, ..] = hrefs.as_slice() else {
        panic!("the book has two sections")
    };
    let files = [first, second];
    let places: Vec<_> = at.iter().map(|&(file, at)| (files[file].clone(), at)).collect();
    let title = |(at, title): (usize, &&str)| PageMark {
        title: (*title).to_owned(),
        parent: None,
        page: Some(at),
    };
    let marks = titles.iter().enumerate();
    keep(
        &book.server,
        &book.digest,
        &Contents::paged(&places, marks.map(title).collect()),
    );
    (first.clone(), second.clone())
}

pub(super) fn numbered(book: &Prepared) -> (String, String) {
    marked(
        book,
        &[(0, 10), (0, 40), (1, 5)],
        &["Chapter 7", "Chapter 8", "Chapter 9"],
    )
}

fn note(book: &Prepared, href: &str) {
    let place = rusqlite::params![book.edition, href];
    book.db
        .execute(
            "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body,
               chapter, created_at, updated_at) VALUES('note', 'ann', 'book', ?, ?, 41, 44, 'q', '', 1, 1, 1)",
            place,
        )
        .unwrap();
}

#[tokio::test]
async fn several_chapters_in_one_file_each_keep_their_printed_number() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (first, second) = numbered(&book);
    of_edition(&book.server, &book.edition).await.unwrap();
    let at = |href: &str, offset| Printed::chapter_at(&book.db, &book.edition, href, offset).unwrap();
    let found = [
        (&first, 9),
        (&first, 10),
        (&first, 39),
        (&first, 40),
        (&second, 4),
        (&second, 5),
    ];
    assert_eq!(
        found.map(|(href, offset)| at(href, offset)),
        [None, Some(7), Some(7), Some(8), Some(8), Some(9)]
    );
    assert_eq!(at("unknown", 5), None);
    assert_eq!(Printed::looked(&book.db, &book.edition, RULE).unwrap(), Some(true));
    assert_eq!(Printed::looked(&book.db, &book.edition, RULE + 1).unwrap(), None);
    let kept = Printed::chapters(&book.db, &book.edition).unwrap();
    assert!(
        kept.len() > 4 && kept.last().unwrap().number == Some(9),
        "every section has a row"
    );
}

#[tokio::test]
async fn books_with_notes_or_a_place_are_looked_at_once_and_only_those() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (first, _) = numbered(&book);
    book.db.execute("DELETE FROM reading_checkpoint", []).unwrap();
    assert!(!next(&book.server).await, "nobody has a note or a place in it");
    note(&book, &first);
    assert!(next(&book.server).await);
    assert_eq!(
        Printed::chapter_at(&book.db, &book.edition, &first, 41).unwrap(),
        Some(8)
    );
    assert!(!next(&book.server).await);
}

#[tokio::test]
async fn a_parts_own_page_is_told_by_the_part_to_plugins_and_has_no_number() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (first, _) = marked(
        &book,
        &[(0, 5), (0, 10), (1, 5)],
        &["Part One", "Chapter 7", "Chapter 8"],
    );
    of_edition(&book.server, &book.edition).await.unwrap();
    let at = |offset| {
        let name = Printed::chapter_name(&book.db, &book.edition, &first, offset).unwrap();
        (
            Printed::chapter_at(&book.db, &book.edition, &first, offset).unwrap(),
            name,
        )
    };
    assert_eq!(at(4), (None, None), "nothing in the contents is before it");
    assert_eq!(at(5), (None, Some("Part One".to_owned())));
    assert_eq!(at(10), (Some(7), Some("Chapter 7".to_owned())));
}

#[tokio::test]
async fn a_missing_book_is_tried_once_and_read_when_it_is_back() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (originals, away) = (book.server.prepare.dirs.originals(), book.state.path().join("away"));
    std::fs::rename(&originals, &away).unwrap();
    note(&book, "text/ch-1.xhtml");
    assert!(next(&book.server).await);
    assert!(!next(&book.server).await, "it isn't tried again");
    assert_eq!(Printed::looked(&book.db, &book.edition, RULE).unwrap(), Some(false));
    std::fs::rename(&away, &originals).unwrap();
    of_edition(&book.server, &book.edition).await.unwrap();
    assert_eq!(Printed::looked(&book.db, &book.edition, RULE).unwrap(), Some(true));
}

#[tokio::test]
async fn a_book_somebody_is_in_the_middle_of_is_read_without_a_note() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (first, second) = numbered(&book);
    assert!(next(&book.server).await && !next(&book.server).await);
    let asked = [book.edition.clone(), "unknown".to_owned()];
    let kept = Printed::stretches(&book.db, &asked).unwrap();
    assert_eq!(kept.len(), 1);
    let rows = &kept[&book.edition];
    assert!(chapters_are_printed(rows));
    let begun: Vec<_> = rows.iter().filter(|row| row.starts).collect();
    let shown = |row: &&Stretch| (row.href.clone(), row.offset, row.number, row.title.clone());
    let title = |number: i32| Some(format!("Chapter {number}"));
    assert_eq!(
        begun.iter().map(shown).collect::<Vec<_>>(),
        [
            (first.clone(), 10, Some(7), title(7)),
            (first.clone(), 40, Some(8), title(8)),
            (second, 5, Some(9), title(9)),
        ]
    );
    let words: i64 = rows.iter().filter(|row| row.href == first).map(|row| row.words).sum();
    let every =
        <crate::Tested as crate::Services>::LibraryCatalogStates::section_words(&book.db, &book.edition).unwrap();
    assert_eq!(words, every[0].words);
}
