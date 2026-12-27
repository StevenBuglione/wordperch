use wordperch_store::writes::{HELPER_WORDS, Word};

use super::shows::{DRAWS, PLACES};
use super::steps::{DEEDS, SOURCES, WORKS};
use super::{CHOICES, ICONS};
use crate::check::sources::EVENTS;

const FROM_THE_START: [(&str, &str); 8] = [
    ("then", "put set message join shelve send"),
    ("work", "keep with without first pick group count compare step ask"),
    ("from", "books highlights notes words chapters people places passages"),
    (
        "kind",
        "book shelf collection own-collection connection minutes number weekday",
    ),
    (
        "icon",
        "moon people cards books list path clock star bookmark chat calendar leaf",
    ),
    ("parts", "book person quote row card covers path section button form"),
    ("at", "home page book-page chapter-end tv-pause"),
    (
        "event",
        "book.finished chapter.completed highlight.created note.created quiz.completed book.added word.looked-up",
    ),
];

fn read_now(under: &str) -> Vec<&'static str> {
    match under {
        "then" => DEEDS.to_vec(),
        "work" => WORKS.to_vec(),
        "from" => SOURCES.map(|(name, _)| name).to_vec(),
        "kind" => CHOICES.map(|(name, _)| name).to_vec(),
        "icon" => ICONS.to_vec(),
        "parts" => DRAWS.to_vec(),
        "at" => PLACES.map(|(name, _)| name).to_vec(),
        _ => EVENTS.to_vec(),
    }
}

#[test]
fn every_later_word_says_which_version_first_read_it() {
    let mut later = Vec::new();
    for (under, start) in FROM_THE_START {
        let start: Vec<&str> = start.split(' ').collect();
        let now = read_now(under);
        assert!(start.iter().all(|word| now.contains(word)), "{under} lost a word");
        later.extend(
            now.into_iter()
                .filter(|word| !start.contains(word))
                .map(|says| (under, says)),
        );
    }
    later.sort_unstable();
    let mut told = HELPER_WORDS.map(|Word { under, says, .. }| (under, says));
    told.sort_unstable();
    assert_eq!(
        later, told,
        "HELPER_WORDS in wordperch-store has to name the first database version whose server reads a new word"
    );
}
