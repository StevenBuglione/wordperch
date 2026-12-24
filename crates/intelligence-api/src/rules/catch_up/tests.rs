use std::collections::HashMap;

use super::*;
use crate::rules::scope::ask_scope;
use wordperch_core::utf16;

const FILLER: &str = "The rain went on over the roofs and nobody in the street looked up at the sky. ";

fn section(chapter: usize, title: &str, starts: &str, ends: &str) -> (String, String) {
    let middle = FILLER.repeat(40);
    (
        format!("c{chapter}.xhtml"),
        format!("Chapter {chapter}: {title}\n{starts}\n{middle}\n{ends}"),
    )
}

fn book() -> Vec<(String, String)> {
    vec![
        section(
            1,
            "The Stair",
            "Wren Hale climbed the stair and Odile Marsh waved from the boat. Wren Hale waved back at Odile Marsh.",
            "Odile Marsh rowed off, and Wren Hale never asked Odile Marsh where to.",
        ),
        section(
            2,
            "The Storm",
            "Wren Hale saw a sail near the rocks, and nobody answered the bell.",
            "The lantern went out and Wren Hale couldn't say who had done it.",
        ),
        section(
            3,
            "The Betrayal",
            "Odile Marsh came back and owned up to the lantern.",
            "Corvin Pell wrote it down.",
        ),
    ]
}

fn read_to(chapter: usize, words: &str) -> Scope {
    let sections = book();
    let (href, text) = &sections[chapter - 1];
    let offset = utf16::utf16_len(text.split(words).next().unwrap());
    let place = Some((href.as_str(), i32::try_from(offset).unwrap()));
    ask_scope(&sections, &HashMap::new(), place, &[]).unwrap()
}

fn told(scope: &Scope, since: Since) -> String {
    let near = Near {
        at: scope.passages.len() - 1,
        chapters: 3,
    };
    catch_up(scope, near, since, "The Lantern").unwrap()
}

fn since(from: i32) -> Since {
    Since {
        from: Some(from),
        past: false,
    }
}

#[test]
fn it_holds_the_place_the_last_sitting_and_the_words_up_to_the_page() {
    let told = told(&read_to(2, "The lantern went out"), since(1));
    assert!(
        told.starts_with("The Lantern\nThey are at chapter 2, The Storm, of 3 chapters."),
        "{told}"
    );
    assert!(told.contains("### chapter 1, The Stair"), "{told}");
    assert!(
        told.contains("Odile Marsh waved from the boat"),
        "how it starts:\n{told}"
    );
    assert!(
        told.contains("never asked Odile Marsh where to"),
        "how it ends:\n{told}"
    );
    assert!(told.contains("[…]"), "the pages between are left out openly:\n{told}");
    assert!(told.contains("## The words up to where they are"), "{told}");
}

#[test]
fn a_name_that_returns_later_is_told_only_as_far_as_it_was_read() {
    let told = told(&read_to(2, "The lantern went out"), since(1));
    assert!(told.contains("- Odile Marsh (person), chapter 1,"), "{told}");
    for later in [
        "came back",
        "owned up",
        "Betrayal",
        "Corvin",
        "chapters 1 to 3",
        "The lantern went out",
    ] {
        assert!(!told.contains(later), "{later} is still ahead:\n{told}");
    }
}

#[test]
fn only_the_chapters_of_the_last_sitting_are_told_again() {
    let told = told(&read_to(3, "Corvin"), since(2));
    assert!(told.contains("### chapter 2, The Storm"), "{told}");
    assert!(!told.contains("### chapter 1"), "{told}");
}

#[test]
fn a_page_past_a_skipped_part_is_said_to_be_past_it() {
    let scope = read_to(1, "Odile Marsh rowed off");
    let skipped = Since { from: None, past: true };
    let told = told(&scope, skipped);
    assert!(told.contains("some pages before it weren't read"), "{told}");
    assert!(told.contains("as far as chapter 1, The Stair"), "{told}");
    assert!(!told.contains("The Storm") && !told.contains("sail"), "{told}");
}

#[test]
fn a_long_book_still_makes_a_short_brief() {
    let sections: Vec<(String, String)> = (1..=40)
        .map(|chapter| section(chapter, "Rain", &"Wren Hale waited. ".repeat(400), "Wren Hale slept."))
        .collect();
    let last = sections.last().unwrap();
    let place = Some((last.0.as_str(), i32::MAX));
    let scope = ask_scope(&sections, &HashMap::new(), place, &[]).unwrap();
    let told = told(&scope, since(1));
    assert!(told.contains("### chapter 36, Rain") && !told.contains("### chapter 35, Rain"));
    assert!(utf16::utf16_len(&told) < 20_000, "{}", utf16::utf16_len(&told));
}

#[test]
fn nothing_read_makes_no_brief() {
    let near = Near { at: 0, chapters: 3 };
    assert_eq!(catch_up(&Scope::default(), near, Since::default(), "The Lantern"), None);
}
