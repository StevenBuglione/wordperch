use std::collections::BTreeMap;

use serde_json::{Value as Json, json};
use wordperch_creations::Creations as Made;
use wordperch_creations_api::format::{Place, Source};
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Because, Kept, Language, Shown};
use wordperch_creations_api::{Creations as _, Need};

use crate::examples::told;
use crate::library::{MadeUp, SUNDAY, asked, book, row, text};
use crate::{file, made};

const LINE: &str = "/rules/0/look/0/from";
const TIME: &str = "/rules/0/when/0/time";
const PICKED: &str = "/rules/0/work/1/pick/count";
const SINCE: &str = "/shows/0/look/0/where/1/at-least/days-from-today";

fn says(name: &str, turned: &[(&str, Json)], language: Language) -> String {
    let mut told_file: Json = serde_json::from_str(file(name)).unwrap();
    for (at, value) in turned {
        *told_file.pointer_mut(at).unwrap() = value.clone();
    }
    let creation = Made::read(&told_file.to_string()).unwrap();
    let plain = Made::plain(&creation, &BTreeMap::new(), language);
    let first = plain.rules.first().or_else(|| plain.shows.first()).unwrap();
    told(first)
}

#[test]
fn turning_a_word_gives_a_sentence_in_both_languages() {
    let week = |day: &str, at: &str| json!({"every": "week", "day": day, "at": at});
    let from = |source: &str, count: i64| vec![(LINE, json!(source)), (PICKED, json!(count))];
    let cases = [
        ("morning-line", vec![(TIME, week("monday", "12:00"))]),
        ("morning-line", vec![(TIME, week("tuesday", "00:15"))]),
        ("morning-line", vec![(TIME, week("wednesday", "01:00"))]),
        ("morning-line", vec![(TIME, week("thursday", "13:05"))]),
        ("morning-line", vec![(TIME, week("saturday", "09:00"))]),
        ("morning-line", from("notes", 1)),
        ("morning-line", from("notes", 2)),
        ("morning-line", from("highlights", 14)),
        ("year-of-books", vec![(SINCE, json!(-1))]),
        ("year-of-books", vec![(SINCE, json!(-7))]),
        ("year-of-books", vec![(SINCE, json!(-30))]),
        ("year-of-books", vec![(SINCE, json!(-90))]),
        ("year-of-books", vec![(SINCE, json!(-180))]),
        ("year-of-books", vec![(SINCE, json!(-45))]),
    ];
    let mut all = String::new();
    for language in [Language::English, Language::Spanish] {
        for (name, turned) in &cases {
            all.push_str(&says(name, turned, language));
            all.push('\n');
        }
    }
    println!("TURNED\n{all}TURNED");
    assert!(
        all == include_str!("turned.txt"),
        "read the sentences aloud, then keep them"
    );
}

#[test]
fn every_permission_has_words_of_its_own() {
    let all = [
        Need::Books,
        Need::Reading,
        Need::Notes,
        Need::Passages,
        Need::ChangeBooks,
        Need::Shelve,
        Need::Write,
        Need::Message,
        Need::Send,
        Need::Ask,
    ];
    let words: std::collections::BTreeSet<_> = all.iter().map(|need| need.words()).collect();
    let ids: std::collections::BTreeSet<_> = all.iter().map(|need| need.id()).collect();
    assert_eq!((words.len(), ids.len()), (all.len(), all.len()));
    assert!(words.iter().all(|words| !words.contains(':')));
}

fn drawn(name: &str, at: Place, library: &MadeUp) -> Vec<Shown> {
    let (creation, kept) = (made(name), Kept::new());
    let chosen = Made::starts(&creation);
    let mut looking = asked(&chosen, &kept, Because::Looking);
    looking.open_book = Some("m1".to_owned());
    Made::show(&creation, at, &looking, library).unwrap()
}

#[test]
fn a_year_of_books_counts_only_the_last_year() {
    let mut library = MadeUp::evening();
    library.books = [("b1", 10), ("b2", 364), ("b3", 400)]
        .map(|(id, days)| {
            let mut read = book(id, id, "Someone", 100, "finished");
            read.values.insert("finished".to_owned(), Value::Day(SUNDAY - days));
            read
        })
        .to_vec();
    let shown = drawn("year-of-books", Place::Page, &library);
    assert!(
        matches!(&shown[0], Shown::Row { value, .. } if value == "2"),
        "{shown:?}"
    );
    assert!(
        matches!(&shown[1], Shown::Covers { books, .. } if *books == ["b1", "b2"]),
        "{shown:?}"
    );
}

#[test]
fn copies_stand_side_by_side_under_their_title() {
    let mut library = MadeUp::evening();
    library.books = vec![
        book("b1", "Emma", "Jane Austen", 900, "not-started"),
        book("b2", "Carmilla", "Sheridan Le Fanu", 120, "finished"),
        book("b3", "Emma", "Jane Austen", 910, "reading"),
    ];
    let shown = drawn("found-twice", Place::Page, &library);
    assert_eq!(shown.len(), 1);
    assert!(
        matches!(&shown[0], Shown::Section { title, parts } if title == "Emma" && parts.len() == 2),
        "{shown:?}"
    );
}

#[test]
fn the_journey_stops_where_the_reader_is() {
    let stop = |name: &str, chapter: i64, at: u32| {
        let values = [
            ("name", text(name)),
            ("chapter", Value::Number(chapter)),
            ("first-seen", Value::Number(i64::from(at))),
            ("book", Value::Book("m1".to_owned())),
        ];
        (Source::Places, row(&values, &[("m1", at)]))
    };
    let mut library = MadeUp::moonstone(150);
    library.inside = vec![
        stop("London", 2, 120),
        stop("Frizinghall", 1, 40),
        stop("The Sands", 3, 300),
    ];
    let stops = [("Frizinghall", "1"), ("London", "2")].map(|(name, line)| (name.to_owned(), line.to_owned()));
    assert_eq!(
        drawn("journey", Place::BookPage, &library),
        [Shown::Path(stops.to_vec())]
    );
}
