use std::collections::HashMap;

use super::*;
use crate::rules::numbers::tests::contents;
use crate::rules::scope::ask_scope;
use wordperch_core::reading::units;

const FERRY: &str = "Tomas Vane had kept the ferry for thirty years.\n\
“Nobody crosses tonight,” said Tomas.\n\
“Then I shall swim,” said Nora.\n\
Nora laughed at the river and pulled off her boots.\n\
“You will drown before the second post,” said Tomas.\n\
“I have drowned before,” said Nora.\n\
Mrs. Pell was a small woman with a voice like a gate.\n\
“Leave the girl alone,” said Mrs. Pell.\n\
“She is no girl,” said Tomas.\n\
“I am standing here,” said Nora.\n\
“Come in and eat,” said Mrs. Pell.\n\
Mr. Vane looked at the water and wished for rain.\n";

const MILL: &str = "Nora walked to the mill before anyone was awake.\n\
Harrowgate was a cold town in the mornings.\n\
“Has Edda been here?” she asked.\n\
Poor Nora had not slept at all.\n\
Tomas followed her with the lantern and said nothing.\n\
Mrs. Pell stayed at home.\n\
Edda killed the miller in the end, and everyone knew it.\n";

fn scope(sections: &[(&str, &str)], (href, at): (&str, i32)) -> Scope {
    let sections: Vec<(String, String)> = sections
        .iter()
        .map(|(href, text)| ((*href).to_owned(), (*text).to_owned()))
        .collect();
    ask_scope(&sections, &HashMap::new(), Some((href, at)), &[]).unwrap()
}

fn after(text: &str, words: &str) -> i32 {
    int(units(text.split_once(words).unwrap().0).len() + units(words).len())
}

fn seen(sections: &[(&str, &str)], place: (&str, i32)) -> ChapterPeople {
    chapter_people(&scope(sections, place), &Numbers::default(), place)
}

fn told(found: &ChapterPeople) -> Vec<(&str, &str, bool)> {
    let people = found.people.iter();
    people
        .map(|one| (one.name.as_str(), one.quote.as_str(), one.here))
        .collect()
}

#[test]
fn everyone_who_did_something_here_has_one_sentence_of_the_book() {
    let found = seen(&[("ferry", FERRY), ("mill", MILL)], ("mill", after(MILL, "at home.")));
    assert_eq!(found.state, Known::Known);
    assert_eq!(
        told(&found),
        [
            ("Nora", "Nora walked to the mill before anyone was awake.", true),
            ("Tomas", "Tomas followed her with the lantern and said nothing.", true),
            (
                "Mrs. Pell",
                "Mrs. Pell was a small woman with a voice like a gate.",
                false
            ),
        ]
    );
    let nora = found.people.first().unwrap();
    let quote = usize::try_from(nora.start).unwrap()..usize::try_from(nora.end).unwrap();
    assert_eq!(string(units(MILL).get(quote).unwrap()), nora.quote);
}

#[test]
fn nothing_after_the_place_is_told() {
    let whole = [("ferry", FERRY), ("mill", MILL)];
    let place = ("mill", after(MILL, "Tomas followed her"));
    let limit = scope(&whole, ("mill", int(units(MILL).len())));
    let found = chapter_people(&limit, &Numbers::default(), place);
    assert_eq!(
        told(&found),
        [
            ("Nora", "Nora walked to the mill before anyone was awake.", true),
            ("Tomas", "“You will drown before the second post,” said Tomas.", false),
        ],
        "the sentence Tomas is in has only begun, and Edda comes later"
    );
    let earlier = chapter_people(&limit, &Numbers::default(), ("ferry", after(FERRY, "rain.")));
    assert!(earlier.people.iter().all(|one| one.href == "ferry"));
}

#[test]
fn a_name_that_may_be_someone_else_is_not_shown_beside_them() {
    let found = seen(&[("ferry", FERRY)], ("ferry", int(units(FERRY).len())));
    let names: Vec<&str> = found.people.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Tomas", "Nora", "Mrs. Pell"], "Mr. Vane may be Tomas Vane");
}

#[test]
fn a_surname_alone_is_the_man_the_book_calls_mister() {
    let more = "Mr. Hale closed the shop and went to look for her.\n\
Hale wondered whether the bridge would hold.\n\
Miss Hale read her letter twice and burned it.\n\
Hale and Miss Hale had not spoken for a week.\n\
Hale asked Miss Hale for the key, and she refused.\n";
    let found = seen(&[("ferry", FERRY), ("shop", more)], ("shop", int(units(more).len())));
    let names: Vec<&str> = found.people.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Mr. Hale", "Miss Hale"]);
}

#[test]
fn a_book_without_people_talking_is_left_alone() {
    let essay = "Mr. Wallace thought the islands were once joined together.\n\
Mr. Wallace believed that the birds had crossed on foot.\n\
Professor Owen wondered at the bones and wrote a paper.\n";
    let found = seen(&[("essay", essay)], ("essay", int(units(essay).len())));
    assert_eq!(found, Known::Unsure.into());
}

#[test]
fn a_chapter_where_nobody_has_come_in_yet_is_empty() {
    let quiet = "The rain fell on Harrowgate for eleven days.\nNora walked in.\n";
    let place = ("quiet", after(quiet, "days."));
    let found = seen(&[("ferry", FERRY), ("quiet", quiet)], place);
    assert_eq!(found, Known::Nobody.into());
    let ahead = scope(
        &[("ferry", FERRY), ("quiet", quiet)],
        ("ferry", int(units(FERRY).len())),
    );
    let found = chapter_people(&ahead, &Numbers::default(), place);
    assert_eq!(found, Known::Nobody.into(), "the saved place is still a chapter behind");
}

#[test]
fn a_quote_is_never_cut_out_of_the_middle_of_someone_talking() {
    let talk = "“My aunt is ill. Tomas went to fetch the doctor yesterday evening,” said Nora, “and he is not back.”\n\
“Where has he gone, then?” cried Mrs. Pell, and dropped the lamp.\n";
    let found = seen(&[("ferry", FERRY), ("talk", talk)], ("talk", int(units(talk).len())));
    let here: Vec<_> = told(&found);
    assert_eq!(
        here,
        [
            ("Nora", "Nora laughed at the river and pulled off her boots.", false),
            (
                "Mrs. Pell",
                "Mrs. Pell was a small woman with a voice like a gate.",
                false
            ),
        ]
    );
}

#[test]
fn a_chapter_begins_where_the_book_says_and_not_where_the_stored_text_was_cut() {
    let sections = [("book".to_owned(), format!("{FERRY}{MILL}"))];
    let (mill, end) = (int(units(FERRY).len()), int(units(&sections[0].1).len()));
    let blocks = HashMap::from([("book".to_owned(), vec![(0, 60), (60, end)])]);
    let place = ("book", mill + after(MILL, "at home."));
    let limit = ask_scope(&sections, &blocks, Some(place), &[]).unwrap();
    assert_eq!(limit.passages.len(), 2);
    let rows = [
        ("Chapter 1", None, "book", 0),
        ("Chapter 2", None, "book", FERRY.encode_utf16().count()),
    ];
    let contents = contents(&rows, &sections);
    let found = chapter_people(&limit, &Numbers::of(Some(&contents)), place);
    let apart = seen(&[("ferry", FERRY), ("mill", MILL)], ("mill", after(MILL, "at home.")));
    assert_eq!(told(&found), told(&apart));
    assert!(found.people.iter().all(|one| one.here == (one.start >= mill)));
}
