use std::collections::BTreeMap;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::format::Place;
use wordperch_creations_api::library::{Assistant, Value};
use wordperch_creations_api::run::{Because, Change, Kept, Sentence, Shown};
use wordperch_creations_api::{Creations as _, Need};

use crate::library::{MadeUp, SUNDAY, Stand, asked, book, pressed, row, text};
use crate::{FILES, made};

const NOBODY: Option<&Stand> = None;

fn told(sentence: &Sentence) -> String {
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
}

#[test]
fn the_summary_is_written_from_the_parts() {
    let plain = Made::plain(&made("sunday-pick"), &BTreeMap::new());
    assert_eq!(
        plain.rules.iter().map(told).collect::<Vec<_>>(),
        [
            "Every [Sunday] at [4 pm], and when you tap “Pick another”, it looks through [all your books] you \
             haven't started and that take at most [3 hours], leaves out the ones in “Picks so far”, picks [one], \
             adds to “Picks so far” and sends you a message."
        ]
    );
    let chosen = BTreeMap::from([("book".to_owned(), "The Moonstone".to_owned())]);
    let plain = Made::plain(&made("suspects"), &chosen);
    assert_eq!(
        plain.rules.iter().map(told).collect::<Vec<_>>(),
        [
            "When you finish a chapter of [The Moonstone], it reads that chapter, asks your AI for this: [Each person \
             who could be guilty, and what they say about where they were or what they did.] and adds to “Suspects”."
        ]
    );
    assert!(plain.assistant.is_some());
}

#[test]
fn every_summary_reads_as_a_sentence() {
    for (name, _) in FILES {
        let plain = Made::plain(&made(name), &BTreeMap::new());
        for said in plain.rules.iter().chain(&plain.shows).map(told) {
            println!("{name}: {said}");
            assert!(
                said.ends_with('.') && said.starts_with(char::is_uppercase),
                "{name}: {said}"
            );
            for bad in ["  ", " .", " ,", ", .", "“”"] {
                assert!(!said.contains(bad), "{name}: {said}");
            }
        }
    }
}

#[test]
fn every_word_that_can_change_leads_to_its_part() {
    let plain = Made::plain(&made("sunday-pick"), &BTreeMap::new());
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
            "choices.shelf",
            "choices.evening",
            "rules.pick.work.tonight.pick.count"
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
    assert!(changes.contains(&Change::Message("Words to try again: 1.".to_owned())));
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
        [Change::Message("Next on your list: The Turn of the Screw.".to_owned())]
    );
    assert_eq!(finish("b2"), []);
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
    assert_eq!(
        add("b7"),
        [Change::Message("New from Sheridan Le Fanu: Uncle Silas.".to_owned())]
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
