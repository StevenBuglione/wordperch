use super::*;
use crate::rules::numbers::tests::{begins, contents, files};

fn asked(titles: [&str; 4], judges: bool) -> (Round, Chapters) {
    let sections = files(&[("one", &["Alder", "Birch"]), ("two", &["Cedar", "Damson"])]);
    let (second, fourth) = (begins(&sections, "one", "Birch"), begins(&sections, "two", "Damson"));
    let places = [("one", 0), ("one", second), ("two", 0), ("two", fourth)];
    let rows: Vec<_> = titles
        .iter()
        .zip(places)
        .map(|(title, (href, offset))| (*title, None, href, offset))
        .collect();
    let contents = contents(&rows, &sections);
    let place = ("two", i32::try_from(fourth + 40).unwrap());
    let numbers = Numbers::of(Some(&contents));
    let chapters = chapters(&read(&sections, place), Kept::default(), Some(place), &numbers);
    (super::super::round(&chapters, judges, "one"), chapters)
}

#[test]
fn a_chapter_is_asked_about_by_its_printed_number() {
    let (round, chapters) = asked(["Chapter X", "Chapter XI", "Chapter XII: Cedar", "Chapter XIII"], true);
    let numbers: Vec<i32> = round.chapters.iter().map(|one| one.number).collect();
    assert_eq!(numbers, [10, 11, 12, 13]);
    let last = round.questions.last().unwrap();
    assert_eq!(
        (last.kind, last.chapter, last.from.spot.chapter),
        (Kind::Words, Some(12), 12)
    );
    for place in round.questions.iter().filter(|one| one.kind == Kind::Place) {
        let name = ["Alder", "Birch", "Cedar"][usize::try_from(place.from.spot.chapter - 10).unwrap()];
        assert!(lit(place).contains(name), "{place:?}");
    }
    let judging = super::super::judging(&chapters, "The Ferry", "An oar.").unwrap();
    assert!(judging.prompt.contains("What happens in chapter 12, “Cedar”, or"));
    assert!(judging.prompt.contains("The keeper of Cedar") && !judging.prompt.contains("The keeper of Birch"));
}

#[test]
fn no_question_needs_a_number_the_book_does_not_print() {
    for titles in [
        ["Alder", "Birch", "Cedar", "Damson"],
        ["Chapter 1", "Chapter 2", "Chapter 1", "Chapter 2"],
    ] {
        let (round, chapters) = asked(titles, true);
        assert_eq!((round.chapters.len(), round.questions.len()), (0, 0), "{titles:?}");
        assert!(super::super::judging(&chapters, "The Ferry", "An oar.").is_none());
    }
    let sections = story();
    let limit = read(&sections, ("c4", 600));
    let without = chapters(&limit, by_path(&told(&limit, PATH)), None, &Numbers::default());
    let round = super::super::round(&without, false, "one");
    let kinds: Vec<Kind> = round.questions.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Order, Kind::Voice], "these need no chapter");
}
