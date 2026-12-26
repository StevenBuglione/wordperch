use std::collections::HashMap;

use super::*;
use crate::rules::scope::ask_scope;
use wordperch_core::reading::units;

const FILLER: &str = "The rain went on over the roofs and nobody in the street looked up at the sky. ";

fn section(chapter: usize, title: &str, lines: &[&str]) -> (String, String) {
    let body = lines.join("\n");
    (
        format!("c{chapter}.xhtml"),
        format!("Chapter {chapter}: {title}\n\n{body}\n{}", FILLER.repeat(90)),
    )
}

fn book() -> Vec<(String, String)> {
    vec![
        section(
            1,
            "The Stair",
            &[
                "Wren Hale walked up the stair every night. Tobias Finch watched the harbour.",
                "Tobias Finch laughed at Wren Hale, who kept the lantern.",
                "They had come from Saltmere, and nobody in Saltmere asked about them.",
            ],
        ),
        section(
            2,
            "The Storm",
            &[
                "Wren Hale saw a sail near Saltmere and called for Tobias Finch.",
                "A stranger named Odile Marsh came ashore. She said Odile Marsh was not her name.",
            ],
        ),
        section(
            3,
            "The Betrayal",
            &[
                "By then Odile Marsh had drowned Tobias Finch, and Corvin Pell knew it.",
                "It was Corvin Pell who wrote it down. Nobody believed Corvin Pell.",
            ],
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

const fn near(at: usize) -> Near {
    Near { at, chapters: 3 }
}

fn whole(scope: &Scope) -> String {
    brief(scope, near(scope.passages.len() - 1), "The Lantern").unwrap()
}

#[test]
fn it_holds_the_place_the_words_the_chapters_and_the_people() {
    let told = whole(&read_to(2, "A stranger"));
    let has = |words: &str| assert!(told.contains(words), "{words} isn't in\n{told}");
    has("The Lantern\nThey are at chapter 2, The Storm, of 3 chapters. That is as far as they have read.");
    has("Wren Hale saw a sail near Saltmere and called for Tobias Finch.");
    has("1. The Stair\n2. The Storm");
    has(
        "- Wren Hale (person), chapters 1 to 2, 3 mentions, often with Tobias Finch. First: “Wren Hale walked up the stair every night.”",
    );
    has("- Saltmere (place), chapters 1 to 2, 3 mentions");
}

#[test]
fn the_people_are_left_out_while_every_word_read_is_already_there() {
    let party =
        "Wren Hale walked up the stair. Tobias Finch laughed at Wren Hale. Wren Hale smiled. Wren Hale laughed.";
    let told = |filler: usize| {
        let sections = [("c1".to_owned(), format!("{party}\n{}", FILLER.repeat(filler)))];
        whole(&ask_scope(&sections, &HashMap::new(), Some(("c1", i32::MAX)), &[]).unwrap())
    };
    let short = told(1);
    assert!(short.contains(party) && !short.contains("## The people"), "{short}");
    let long = told(90);
    assert!(long.contains("- Wren Hale (person)"), "{long}");
}

#[test]
fn nothing_past_the_readers_place_is_in_it() {
    let told = whole(&read_to(2, "A stranger"));
    for later in ["Odile", "stranger", "Betrayal", "Corvin", "drowned"] {
        assert!(!told.contains(later), "{later} is still ahead:\n{told}");
    }
    let further = whole(&read_to(2, "She said"));
    assert!(further.contains("Odile Marsh came ashore"));
    assert!(
        !further.contains("not her name"),
        "the rest of the paragraph isn't read"
    );
}

#[test]
fn from_every_place_in_a_book_the_voice_is_given_nothing_later() {
    let told = [
        ["Charlotte Lucas sat by Elizabeth.", "Mr. Collins bowed to Elizabeth."],
        [
            "Mr. Collins walked with Charlotte Lucas.",
            "Charlotte Lucas is to marry him.",
        ],
        ["Mrs. Collins met Elizabeth at the door.", "Mr. and Mrs. Collins bowed."],
    ];
    let mark = |chapter: usize, at: usize| format!("Stone{}", ["Ash", "Bay", "Elm"][chapter].repeat(at + 1));
    let sections: Vec<(String, String)> = (0..3)
        .map(|chapter| {
            let lines: Vec<String> = (0..2)
                .map(|at| format!("{} {} {}", mark(chapter, at), told[chapter][at], FILLER.repeat(6)))
                .collect();
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            section(chapter + 1, "A Visit", &lines)
        })
        .collect();
    let places: Vec<(usize, usize)> = (0..3).flat_map(|chapter| (0..2).map(move |at| (chapter, at))).collect();
    for (read, &(chapter, at)) in places.iter().enumerate().skip(1) {
        let (href, text) = &sections[chapter];
        let offset = utf16::utf16_len(text.split(&format!("{} ", mark(chapter, at))).next().unwrap());
        let place = Some((href.as_str(), i32::try_from(offset).unwrap()));
        let given = whole(&ask_scope(&sections, &HashMap::new(), place, &[]).unwrap());
        for (later, &(chapter, at)) in places.iter().enumerate() {
            let held = given.contains(&format!("{} ", mark(chapter, at)));
            assert!(later < read || !held, "{} is still ahead:\n{given}", mark(chapter, at));
        }
        assert_eq!(given.contains("Mrs. Collins"), read > 4, "at place {read}:\n{given}");
    }
}

#[test]
fn a_reader_who_went_back_is_told_from_where_they_are() {
    let scope = read_to(2, "A stranger");
    let told = brief(&scope, near(1), "The Lantern").unwrap();
    assert!(told.contains(
        "They are at chapter 1, The Stair, of 3 chapters. They had already read as far as chapter 2, The Storm."
    ));
    let words = told.split("## ").nth(1).unwrap();
    assert!(words.contains("walked up the stair") && !words.contains("called for Tobias"));
}

#[test]
fn a_book_nobody_has_begun_has_none() {
    assert_eq!(brief(&Scope::default(), near(0), "The Lantern"), None);
    let begun = read_to(1, "Chapter 1");
    assert_eq!((begun.up_to, begun.passages.len()), (Some(1), 0));
    assert_eq!(brief(&begun, near(0), "The Lantern"), None);
}

#[test]
fn a_long_book_keeps_it_short() {
    let person = |which: usize| {
        let letter = |at: usize| char::from(b'a' + u8::try_from(at % 26).unwrap());
        format!("Mara{0}{1} Quill{0}{1}", letter(which), letter(which / 26))
    };
    let mut passages = Vec::new();
    for chapter in 1..=200 {
        let title = format!("Chapter {chapter}: {}", "Long title ".repeat(5));
        for (at, text) in std::iter::once(title)
            .chain((0..10).map(|at| {
                format!(
                    "{} laughed at {}. {}",
                    person(chapter),
                    person(chapter + at),
                    FILLER.repeat(2)
                )
            }))
            .enumerate()
        {
            let (start, text) = (i32::try_from(at).unwrap() * 2_000, units(&text));
            let end = start + i32::try_from(text.len()).unwrap();
            let href = format!("c{chapter}.xhtml");
            passages.push(Passage {
                chapter: i32::try_from(chapter).unwrap(),
                href,
                start,
                end,
                text,
            });
        }
    }
    let scope = Scope {
        up_to: Some(200),
        passages,
        notes: Vec::new(),
    };
    let told = whole(&scope);
    assert!(
        utf16::utf16_len(&told) < 18_000,
        "{} characters",
        utf16::utf16_len(&told)
    );
    assert_eq!(told.matches("\n- ").count(), MOST_NAMES);
    assert!(told.contains("200. Long title") && !told.contains("\n1. Long title"));
}

#[test]
fn a_cut_never_splits_a_word_or_a_letter() {
    let passage = |text: &str| Passage {
        chapter: 1,
        href: "c1".into(),
        start: 0,
        end: 9,
        text: units(text),
    };
    assert_eq!(joined(&[passage("the lantern hung")], 9), "hung");
    assert_eq!(joined(&[passage("the lantern hung")], 90), "the lantern hung");
    let passage = Passage {
        chapter: 1,
        href: "c1".into(),
        start: 0,
        end: 4,
        text: units("🦉🦉"),
    };
    assert_eq!(joined(std::slice::from_ref(&passage), 3), "🦉");
}
