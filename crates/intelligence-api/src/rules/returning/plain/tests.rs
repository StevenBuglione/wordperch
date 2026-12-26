use super::*;
use crate::rules::numbers::tests::contents;
use crate::rules::scope::ask_scope;
use std::collections::HashMap;

const BEFORE: &str = "The keeper wound the clock. Nobody came down to the quay.";
const OPENING: &str = "Morning found the harbour under snow.";

fn stopped_at(near: &str, apart: bool) -> (i32, String) {
    let filler = "The tide went out and the tide came in. ".repeat(30);
    let first = format!("CHAPTER I.\n\n{filler}{BEFORE}\n\n");
    let second = format!("CHAPTER II.\n\n{OPENING} The gulls rose. {filler}");
    let (sections, rows) = if apart {
        let sections = vec![("one".to_owned(), first), ("two".to_owned(), second)];
        (sections, [("Chapter 1", None, "one", 0), ("Chapter 2", None, "two", 0)])
    } else {
        let begins = first.encode_utf16().count();
        let sections = vec![("one".to_owned(), format!("{first}{second}"))];
        (
            sections,
            [("Chapter 1", None, "one", 0), ("Chapter 2", None, "one", begins)],
        )
    };
    let kept = contents(&rows, &sections);
    let numbers = Numbers::of(Some(&kept));
    let (href, text) = sections.iter().find(|(_, text)| text.contains(near)).unwrap();
    let place = (href.as_str(), int(text.find(near).unwrap()));
    let texts: Texts = sections.iter().map(|(href, text)| (href.clone(), u(text))).collect();
    let limit = ask_scope(&sections, &HashMap::new(), Some(place), &[]).unwrap();
    let told = plain(&limit, &texts, &[])
        .numbered(&limit, &numbers)
        .last_lines
        .unwrap();
    let own = texts.get(&told.spot.href).unwrap();
    let cited = own.get(index(told.spot.start)..index(told.spot.end)).unwrap();
    assert_eq!(string(cited), told.quote);
    (told.spot.chapter, told.quote)
}

#[test]
fn at_a_chapters_first_words_the_last_lines_are_those_of_the_chapter_before() {
    for apart in [false, true] {
        for near in ["CHAPTER II.", "Morning", "found the harbour"] {
            let (chapter, lines) = stopped_at(near, apart);
            assert_eq!(chapter, 1, "from {near}: {lines}");
            assert!(lines.ends_with(BEFORE), "from {near}: {lines}");
        }
    }
}

#[test]
fn once_a_sentence_of_the_new_chapter_is_read_only_its_own_words_are_told() {
    for apart in [false, true] {
        assert_eq!(stopped_at("The gulls", apart), (2, OPENING.to_owned()));
    }
}
