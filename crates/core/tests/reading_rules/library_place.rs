use std::convert::Infallible;

use wordperch_core::reading::kavita::{KavitaProgress, ReadPlace};
use wordperch_core::reading::library_place::{
    LibraryPlace, PageStart, Span, apart, place_by_file, place_by_page, worth_offering,
};

fn spans(lengths: &[i64]) -> Vec<Span> {
    lengths
        .iter()
        .enumerate()
        .map(|(i, length)| Span {
            href: format!("c{i}"),
            length: *length,
        })
        .collect()
}

fn read(pages_read: i32, pages: i32) -> KavitaProgress {
    KavitaProgress {
        pages_read,
        pages,
        last_read_at: Some("1970-01-01T00:20:00Z".into()),
    }
}

fn by_file(spans: &[Span], progress: &KavitaProgress, anchor: Option<&str>) -> Option<LibraryPlace> {
    place_by_file(spans, progress, anchor, |_| {
        Ok::<_, Infallible>(Some("One.\n\nTwo.\n\nThree.".to_owned()))
    })
    .unwrap()
}

fn by_page(spans: &[Span], progress: &KavitaProgress, starts: &[(&str, i32)]) -> Option<LibraryPlace> {
    place_by_page(spans, progress, |page| {
        let start = usize::try_from(page).ok().and_then(|page| starts.get(page));
        Ok::<_, Infallible>(start.map(|(href, offset)| PageStart {
            href: (*href).to_owned(),
            offset: *offset,
        }))
    })
    .unwrap()
}

fn found(place: Option<LibraryPlace>) -> (String, i32, i64, bool) {
    let LibraryPlace { place, reach } = place.unwrap();
    (place.href, place.offset, reach, place.whole)
}

#[test]
fn a_file_is_only_known_to_its_length_until_the_library_names_a_paragraph() {
    let book = spans(&[3_000, 50_000, 40_000]);
    assert_eq!(
        found(by_file(&book, &read(1, 3), None)),
        ("c1".into(), 0, 50_000, false)
    );
    assert_eq!(
        found(by_file(&book, &read(1, 3), Some("//BODY/P[3]"))),
        ("c1".into(), 6, 2_000, false)
    );
    assert_eq!(found(by_file(&book, &read(1, 3), Some(" "))).2, 50_000);
}

#[test]
fn another_number_of_files_widens_the_estimate_by_a_file_on_each_side() {
    let book = spans(&[3_000, 50_000, 40_000, 7_000]);
    assert_eq!(
        found(by_file(&book, &read(4, 8), None)),
        ("c2".into(), 0, 97_000, false)
    );
}

fn one_file(text: &str, progress: &KavitaProgress) -> (String, i32, i64, bool) {
    let length = i64::try_from(text.encode_utf16().count()).unwrap();
    let place = place_by_file(&spans(&[length]), progress, None, |_| {
        Ok::<_, Infallible>(Some(text.to_owned()))
    });
    found(place.unwrap())
}

#[test]
fn one_file_for_many_library_pages_opens_at_that_share_of_its_text() {
    let paragraphs = vec!["The lamp was lit. 🪔".repeat(5); 1_000].join("\n\n");
    let place = one_file(&paragraphs, &read(41, 100));
    assert_eq!(place, ("c0".into(), 409 * 102, 2_039, false));

    let unbroken = "lamp ".repeat(20_000);
    assert_eq!(one_file(&unbroken, &read(41, 100)).1, 41_000);
    let lamps = "🪔🪔🪔 ".repeat(20_000);
    let offset = one_file(&lamps, &read(33, 100)).1;
    assert_eq!((offset % 7, offset / 7), (0, 6_600));
}

#[test]
fn a_cover_and_title_page_do_not_push_a_one_file_book_forward() {
    let text = "lamp ".repeat(20_000);
    assert_eq!(one_file(&text, &read(2, 3)).1, 0);
    assert_eq!(one_file(&text, &read(100, 100)), ("c0".into(), 0, 100_000, true));
}

#[test]
fn nothing_read_is_no_place() {
    let book = spans(&[3_000, 50_000]);
    assert_eq!(by_file(&book, &read(0, 2), None), None);
    assert_eq!(by_page(&book, &read(0, 2), &[]), None);
    assert_eq!(by_file(&[], &read(1, 2), None), None);
    assert_eq!(by_page(&[], &read(1, 2), &[]), None);
}

#[test]
fn a_pdf_page_counted_from_one_is_the_same_page_here() {
    let book = spans(&[9_000, 9_000]);
    let starts = [("c0", 0), ("c0", 3_000), ("c0", 6_000), ("c1", 0), ("c1", 5_000)];
    assert_eq!(
        found(by_page(&book, &read(1, 5), &starts)),
        ("c0".into(), 0, 3_000, false)
    );
    assert_eq!(
        found(by_page(&book, &read(2, 5), &starts)),
        ("c0".into(), 3_000, 3_000, false)
    );
    assert_eq!(
        found(by_page(&book, &read(4, 5), &starts)),
        ("c1".into(), 0, 5_000, false)
    );
    assert_eq!(found(by_page(&book, &read(5, 5), &starts)), ("c1".into(), 0, 0, true));
}

#[test]
fn a_scan_without_words_has_a_section_for_each_page() {
    let book = spans(&[0, 0, 0, 0]);
    assert_eq!(found(by_page(&book, &read(3, 4), &[])), ("c2".into(), 0, 1, false));
}

#[test]
fn a_pdf_whose_pages_are_not_known_opens_at_the_chapter_that_holds_that_share() {
    let book = spans(&[1_000, 60_000, 39_000]);
    assert_eq!(
        found(by_page(&book, &read(41, 100), &[])),
        ("c1".into(), 0, 100_000, false)
    );
    assert_eq!(found(by_page(&book, &read(70, 100), &[])).0, "c2");
    assert_eq!(found(by_page(&book, &read(70, 100), &[("gone", 0); 80])).0, "c2");
}

#[test]
fn distance_counts_text_or_pages() {
    let book = spans(&[1_000, 2_000]);
    let at = |href: &str, offset| ReadPlace::new(href, offset, 0);
    assert_eq!(apart(&book, &at("c0", 400), &at("c1", 100)), Some(700));
    assert_eq!(apart(&book, &at("c1", 100), &at("c0", 400)), Some(700));
    assert_eq!(apart(&book, &at("gone", 0), &at("c0", 0)), None);
    let scan = spans(&[0, 0, 0]);
    assert_eq!(apart(&scan, &at("c0", 9_000), &at("c2", 0)), Some(2));
}

#[test]
fn only_a_newer_place_further_away_than_it_could_be_wrong_by_is_offered() {
    let book = spans(&[10_000, 10_000, 10_000]);
    let theirs = by_file(&book, &read(2, 3), None).unwrap();
    let ours = |href: &str, offset, at| ReadPlace::new(href, offset, at);
    assert!(worth_offering(&book, &ours("c0", 500, 1_000), &theirs));
    assert!(
        !worth_offering(&book, &ours("c0", 500, 1_200), &theirs),
        "saved here at the same time"
    );
    assert!(
        !worth_offering(&book, &ours("c0", 500, 2_000), &theirs),
        "saved here since"
    );
    assert!(
        !worth_offering(&book, &ours("c1", 9_900, 1_000), &theirs),
        "just before it"
    );
    assert!(
        !worth_offering(&book, &ours("c2", 9_000, 1_000), &theirs),
        "in the same file"
    );
    let finished = by_file(&book, &read(3, 3), None).unwrap();
    assert!(
        !worth_offering(&book, &ours("c0", 500, 1_000), &finished),
        "finished there"
    );
}
