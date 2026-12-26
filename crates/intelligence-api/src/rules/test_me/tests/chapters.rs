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
    let chapters = chapters(
        &read(&sections, place),
        Kept::default(),
        Some(place),
        ("The Ferry", Some(&contents)),
    );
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
fn a_chapter_without_a_number_is_asked_about_by_its_name() {
    let titles = ["The Alder", "The Birch", "The Cedar", "The Damson"];
    let (round, chapters) = asked(titles, true);
    assert_eq!(round.chapters, []);
    let names: Vec<&str> = round.names.iter().map(|name| name.title.as_str()).collect();
    assert_eq!(names, titles);
    let last = round.questions.last().unwrap();
    assert_eq!((last.kind, last.chapter, last.name), (Kind::Words, None, Some(2)));
    let places = round.questions.iter().filter(|one| one.kind == Kind::Place);
    assert!(places.clone().count() > 0);
    for place in places {
        let name = names[usize::try_from(place.name.unwrap()).unwrap()].trim_start_matches("The ");
        assert!(lit(place).contains(name), "{place:?}");
    }
    assert!(round.questions.iter().all(|one| one.from.spot.chapter == 0));
    let judging = super::super::judging(&chapters, "The Ferry", "An oar.").unwrap();
    assert!(judging.prompt.contains("What happens in the chapter “The Cedar”, or"));
    assert!(judging.prompt.contains("The keeper of Cedar") && !judging.prompt.contains("The keeper of Birch"));
}

#[test]
fn a_name_that_two_chapters_share_is_never_asked_about() {
    let (round, chapters) = asked(["Alice", "The Birch", "Alice", "The Damson"], true);
    assert_eq!(round.names.len(), 4);
    assert!(
        round
            .questions
            .iter()
            .all(|one| ![Some(0), Some(2)].contains(&one.name))
    );
    assert!(super::super::judging(&chapters, "The Ferry", "An oar.").is_none());
    let (round, _) = asked(["Chapter 1", "Chapter 2", "Chapter 1", "Chapter 2"], true);
    assert_eq!(round.questions, [], "nobody can tell these apart");
}

#[test]
fn a_judged_answer_carries_no_made_up_number() {
    let titles = ["The Alder", "The Birch", "The Cedar", "The Damson"];
    let (_, chapters) = asked(titles, true);
    let judging = super::super::judging(&chapters, "The Ferry", "An oar.").unwrap();
    let long = |passage: &Passage| string(&passage.text).starts_with("The valley kept");
    let at = 1 + judging.passages.iter().position(long).unwrap();
    let told = |text: &str, quote: &str, covered: bool| json!({"text": text, "passages": [at], "quote": quote, "covered": covered});
    let answer = json!({"points": [
        told("The valley keeps its own hours", "The valley kept its own hours", true),
        told("The ferry keeps none", "the ferry kept none at all", false),
    ]});
    let read: Vec<String> = chapters.limit.passages.iter().map(|one| string(&one.text)).collect();
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    let ahead = Ahead::new(&read, &["Nobody came back from the river that winter."]);
    let judged = judged(&chapters, &ahead, &judging, "An oar.", &answer).unwrap();
    assert_eq!((judged.covered.len(), judged.left.len()), (1, 1));
    let mut lines = judged.covered.iter().chain(&judged.left).flat_map(|line| &line.from);
    assert!(lines.all(|from| from.spot.chapter == 0));
}

#[test]
fn no_question_needs_a_chapter_in_a_book_without_contents() {
    let sections = story();
    let limit = read(&sections, ("c4", 600));
    let without = chapters(&limit, by_path(&told(&limit, PATH)), None, ("", None));
    let round = super::super::round(&without, false, "one");
    let kinds: Vec<Kind> = round.questions.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Order, Kind::Voice], "these need no chapter");
    assert_eq!((round.chapters.len(), round.names.len()), (0, 0));
}
