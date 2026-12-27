use std::collections::BTreeMap;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::format::Place;
use wordperch_creations_api::library::{Assistant, Value};
use wordperch_creations_api::run::{Because, Change, Kept, Language, Sentence, Shown, Stopped};
use wordperch_creations_api::{Creations as _, Need};

use crate::library::{MadeUp, SUNDAY, Stand, asked, book, pressed, row, text};
use crate::{FILES, made, message};

const NOBODY: Option<&Stand> = None;

pub(crate) fn told(sentence: &Sentence) -> String {
    sentence
        .iter()
        .map(|said| {
            if said.change.is_some() {
                format!("[{}]", said.words)
            } else {
                said.words.clone()
            }
        })
        .collect()
}

#[test]
fn every_example_is_read() {
    for (name, text) in FILES {
        if let Err(problems) = Made::read(text) {
            panic!("{name}: {problems:#?}");
        }
    }
}

#[test]
fn what_each_may_do_is_worked_out_from_its_parts() {
    let needs = |name: &str| Made::needs(&made(name));
    assert_eq!(needs("sunday-pick"), [Need::Books, Need::Reading, Need::Message]);
    assert_eq!(needs("suspects"), [Need::Reading, Need::Passages, Need::Ask]);
    assert_eq!(needs("word-cards"), [Need::Reading, Need::Message]);
    assert_eq!(needs("book-club"), [Need::Reading, Need::Send]);
    assert_eq!(needs("journey"), [Need::Passages]);
    assert_eq!(needs("found-twice"), [Need::Books, Need::ChangeBooks]);
    assert_eq!(needs("reading-order"), [Need::Books, Need::Reading, Need::Message]);
    assert_eq!(needs("keep-finished"), [Need::Books, Need::Reading, Need::Shelve]);
    assert_eq!(
        needs("reading-diary"),
        [Need::Books, Need::Reading, Need::Notes, Need::Write]
    );
}

#[test]
fn every_summary_is_a_sentence_a_friend_would_say() {
    let mut right = true;
    for (language, file) in [
        (Language::English, include_str!("said.en.txt")),
        (Language::Spanish, include_str!("said.es.txt")),
    ] {
        let mut all = String::new();
        for (name, _) in FILES {
            let plain = Made::plain(&made(name), &BTreeMap::new(), language);
            all.push_str(name);
            all.push('\n');
            for said in plain.rules.iter().chain(&plain.shows).map(told) {
                all.push_str("  ");
                all.push_str(&said);
                all.push('\n');
            }
        }
        println!("SAID {language:?}\n{all}SAID");
        right &= all == file;
    }
    assert!(
        right,
        "the sentences changed: read them aloud, then keep them in said.*.txt"
    );
}

#[test]
fn a_choice_that_was_made_is_said_by_its_name() {
    let chosen = BTreeMap::from([
        ("shelf".to_owned(), "Rainy days".to_owned()),
        ("evening".to_owned(), "2 hours".to_owned()),
    ]);
    let plain = Made::plain(&made("sunday-pick"), &chosen, Language::English);
    assert_eq!(
        told(&plain.rules[0]),
        "Every [Sunday] at [4 pm] it picks [one] of the books in [Rainy days] you haven’t started, at most [2 hours] \
         long, never the same one twice, and sends you a message."
    );
}

#[test]
fn a_finished_book_goes_in_the_diary_with_as_many_lines_as_they_chose() {
    let creation = made("reading-diary");
    let library = MadeUp::moonstone(150);
    for lines in [0, 1, 3] {
        let chosen = BTreeMap::from([("lines".to_owned(), Value::Number(lines))]);
        let event = Because::Event(row(&[("book", Value::Book("m1".to_owned()))], &[]));
        let kept = Kept::new();
        let ran = Made::run(&creation, "write", &asked(&chosen, &kept, event), &library, NOBODY).unwrap();
        let book = "m1".to_owned();
        let lines = usize::try_from(lines).unwrap();
        assert_eq!(ran.changes, [Change::Write { book, lines }]);
    }
}

#[test]
fn every_word_that_can_change_leads_to_its_part() {
    let plain = Made::plain(&made("sunday-pick"), &BTreeMap::new(), Language::English);
    let changes: Vec<&str> = plain
        .rules
        .iter()
        .flatten()
        .filter_map(|said| said.change.as_deref())
        .collect();
    assert_eq!(
        changes,
        [
            "rules.pick.when.0.time.day",
            "rules.pick.when.0.time.at",
            "rules.pick.work.tonight.pick.count",
            "choices.shelf",
            "choices.evening"
        ]
    );
}

#[test]
fn a_card_comes_back_later_each_time_it_is_known() {
    let creation = made("word-cards");
    let chosen = Made::starts(&creation);
    let mut kept = Kept::new();
    let event = row(
        &[
            ("word", text("perdition")),
            ("meaning", text("ruin")),
            ("sentence", text("It led only to perdition.")),
            ("book", Value::Book("m1".to_owned())),
            ("chapter", Value::Number(1)),
        ],
        &[("m1", 100)],
    );
    let library = MadeUp::moonstone(150);
    let step = |rule: &str, because: Because, kept: &mut Kept| {
        let ran = Made::run(&creation, rule, &asked(&chosen, kept, because), &library, NOBODY).unwrap();
        Made::keep(&creation, kept, &ran.changes);
        ran.changes
    };
    step("keep", Because::Event(event), &mut kept);
    let changes = step("ask", Because::Time, &mut kept);
    assert!(changes.contains(&message("Words to try again: 1.", None)));
    let card = kept["cards"][0].clone();
    step("knew", pressed(Some(card), &[]), &mut kept);
    assert_eq!(kept["cards"][0].get("due"), Some(&Value::Day(SUNDAY + 7)));
    assert_eq!(kept["cards"][0].get("asked"), Some(&Value::YesNo(false)));
}

#[test]
fn a_line_goes_only_to_the_place_the_reader_chose() {
    let creation = made("book-club");
    let chosen = BTreeMap::from([
        ("book".to_owned(), Value::Book("m1".to_owned())),
        ("club".to_owned(), text("Thursday club")),
    ]);
    let line = row(
        &[
            ("line", text("")),
            ("chapter", Value::Number(2)),
            ("sent", Value::YesNo(false)),
        ],
        &[("m1", 200)],
    );
    let kept = Kept::from([("lines".to_owned(), vec![line.clone()])]);
    let because = pressed(Some(line), &[("line", "Never trust {club} or {choice.club}.")]);
    let ran = Made::run(
        &creation,
        "send",
        &asked(&chosen, &kept, because),
        &MadeUp::moonstone(250),
        NOBODY,
    )
    .unwrap();
    assert_eq!(
        ran.changes[0],
        Change::Send {
            to: "Thursday club".to_owned(),
            text: "Chapter 2: Never trust {club} or {choice.club}.".to_owned(),
        }
    );
}

#[test]
fn copies_are_found_and_joined_only_when_asked() {
    let creation = made("found-twice");
    let mut library = MadeUp::evening();
    library
        .books
        .push(book("b9", "The time machine", "H. G. WELLS", 168, "not-started"));
    let (chosen, kept) = (BTreeMap::new(), Kept::new());
    let shown = Made::show(
        &creation,
        Place::Page,
        &asked(&chosen, &kept, Because::Looking),
        &library,
    )
    .unwrap();
    assert_eq!(shown.len(), 1);
    assert!(matches!(&shown[0], Shown::Section { parts, .. } if parts.len() == 2));
    let because = pressed(Some(library.books[0].clone()), &[]);
    let ran = Made::run(&creation, "join", &asked(&chosen, &kept, because), &library, NOBODY).unwrap();
    assert_eq!(
        ran.changes,
        [Change::Join {
            keep: "b1".to_owned(),
            books: vec!["b9".to_owned()]
        }]
    );
}

#[test]
fn the_next_book_follows_only_a_book_from_the_list() {
    let creation = made("reading-order");
    let mut library = MadeUp::evening();
    library
        .shelves
        .insert("Ghosts".to_owned(), vec!["b4".to_owned(), "b3".to_owned()]);
    let chosen = BTreeMap::from([("shelf".to_owned(), text("Ghosts"))]);
    let kept = Kept::new();
    let finish = |id: &str| {
        let event = row(&[("book", Value::Book(id.to_owned()))], &[]);
        Made::run(
            &creation,
            "next",
            &asked(&chosen, &kept, Because::Event(event)),
            &library,
            NOBODY,
        )
        .unwrap()
        .changes
    };
    assert_eq!(
        finish("b4"),
        [message("Next in your collection: The Turn of the Screw.", Some("b3"))]
    );
    assert_eq!(finish("b2"), []);
}

#[test]
fn a_finished_book_goes_into_the_collection_that_was_chosen() {
    let creation = made("keep-finished");
    let mut library = MadeUp::evening();
    library.shelves.insert("Ghosts".to_owned(), Vec::new());
    let kept = Kept::new();
    let event = || Because::Event(row(&[("book", Value::Book("b4".to_owned()))], &[]));
    let chosen = BTreeMap::from([("shelf".to_owned(), text("Ghosts"))]);
    let run = |library: &MadeUp| Made::run(&creation, "keep", &asked(&chosen, &kept, event()), library, NOBODY);
    let put = Change::Shelve {
        shelf: "Ghosts".to_owned(),
        book: "b4".to_owned(),
    };
    assert_eq!(run(&library).unwrap().changes, [put]);
    library.gone.push(text("Ghosts"));
    assert_eq!(run(&library), Err(Stopped::ChooseAgain("shelf".to_owned())));
}

#[test]
fn a_new_book_counts_only_when_its_writer_is_known() {
    let creation = made("writers-i-like");
    let mut library = MadeUp::evening();
    library
        .books
        .push(book("b7", "Uncle Silas", "Sheridan Le Fanu", 900, "not-started"));
    let (chosen, kept) = (BTreeMap::new(), Kept::new());
    let add = |id: &str| {
        let event = row(&[("book", Value::Book(id.to_owned()))], &[]);
        Made::run(
            &creation,
            "arrives",
            &asked(&chosen, &kept, Because::Event(event)),
            &library,
            NOBODY,
        )
        .unwrap()
        .changes
    };
    let found = add("b7");
    assert!(matches!(&found[0], Change::Put { list, .. } if list == "found"));
    assert_eq!(
        found[1..],
        [message("New from Sheridan Le Fanu: Uncle Silas.", Some("b7"))]
    );
    assert_eq!(add("b2"), []);
}

#[test]
fn the_stand_in_answers() {
    let stand = Stand::default();
    let creation = made("suspects");
    let ask = creation.rules[0].work.iter().find_map(|work| match &work.does {
        wordperch_creations_api::format::Does::Ask(ask) => Some(ask),
        _ => None,
    });
    assert_eq!(stand.rows(ask.unwrap(), &[]), Ok(Vec::new()));
}
