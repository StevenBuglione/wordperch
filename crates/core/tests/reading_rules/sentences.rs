use wordperch_core::reading::sentences::{SHORTENED, closes, ends_shortened, is_end, is_initial};
use wordperch_core::reading::units;

use crate::support::{fixture, items, text};

fn told(words: &str) -> Vec<String> {
    let all = units(words);
    let mut found = Vec::new();
    let mut from = 0;
    for at in 0..all.len() {
        if !is_end(&all, at) {
            continue;
        }
        let closed = all[at + 1..].iter().take_while(|unit| closes(**unit)).count();
        let end = at + 1 + closed;
        found.push(String::from_utf16(&all[from..end]).unwrap().trim().to_owned());
        from = end;
    }
    found
}

#[test]
fn a_sentence_ends_where_the_app_ends_it() {
    let shared = fixture("sentences.json");
    let words: Vec<&str> = items(&shared, "shortened")
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert_eq!(SHORTENED, words);
    let initials: String = ('A'..='Z').filter(|letter| is_initial(*letter)).collect();
    assert_eq!(initials, text(&shared, "initials"));
    for case in items(&shared, "cases") {
        let expected: Vec<&str> = items(case, "sentences")
            .iter()
            .map(|one| one.as_str().unwrap())
            .collect();
        assert_eq!(told(text(case, "text")), expected);
    }
}

#[test]
fn a_short_form_counts_only_as_a_word_of_its_own() {
    assert!(ends_shortened(&units("asked Mr")));
    assert!(ends_shortened(&units("asked J")));
    assert!(!ends_shortened(&units("asked for more CoMr")));
    assert!(!ends_shortened(&units("so am I")));
    assert!(!ends_shortened(&units("")));
}
