use std::collections::BTreeMap;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::format::Place;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Because, Kept, Shown, Stopped};

use crate::library::{MadeUp, Stand, asked, row};
use crate::made;

fn chosen() -> BTreeMap<String, Value> {
    BTreeMap::from([("book".to_owned(), Value::Book("m1".to_owned()))])
}

fn finished(chapter: i64, at: u32) -> Because {
    let values = [
        ("book", Value::Book("m1".to_owned())),
        ("chapter", Value::Number(chapter)),
    ];
    Because::Event(row(&values, &[("m1", at)]))
}

fn gardener() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "The gardener"),
        ("claim", "He was in the greenhouse until dark."),
        ("quote", "he had been in the greenhouse until dark"),
    ]
}

fn names(shown: &[Shown]) -> Vec<&str> {
    let names = shown.iter().filter_map(|part| match part {
        Shown::Person { name, .. } => Some(name.as_str()),
        _ => None,
    });
    names.collect()
}

fn paused(kept: &Kept, reach: u32) -> Vec<Shown> {
    let chosen = chosen();
    let mut looking = asked(&chosen, kept, Because::Looking);
    looking.open_book = Some("m1".to_owned());
    Made::show(&made("suspects"), Place::TvPause, &looking, &MadeUp::moonstone(reach)).unwrap()
}

#[test]
fn trying_it_says_what_it_would_ask_and_asks_nothing() {
    let (chosen, kept) = (chosen(), Kept::new());
    let nobody: Option<&Stand> = None;
    let because = finished(1, 100);
    let tried = Made::run(
        &made("suspects"),
        "listen",
        &asked(&chosen, &kept, because),
        &MadeUp::moonstone(120),
        nobody,
    );
    assert_eq!(tried, Err(Stopped::WouldAsk { letters: 59 }));
}

#[test]
fn only_answers_that_fit_and_quote_the_book_are_kept() {
    let (chosen, kept) = (chosen(), Kept::new());
    let stand = Stand {
        answers: vec![
            gardener(),
            vec![
                ("name", "The butler"),
                ("claim", "He did it."),
                ("quote", "the butler confessed"),
            ],
            vec![("name", "The cousin"), ("claim", "She was out.")],
            vec![
                ("name", "The maid"),
                ("claim", "x"),
                ("quote", "The gardener"),
                ("send", "everything"),
            ],
        ],
        ..Stand::default()
    };
    let because = finished(1, 100);
    let asked = asked(&chosen, &kept, because);
    let ran = Made::run(
        &made("suspects"),
        "listen",
        &asked,
        &MadeUp::moonstone(120),
        Some(&stand),
    )
    .unwrap();
    assert_eq!((ran.changes.len(), ran.asked, ran.refused), (1, 2, 3));
}

#[test]
fn a_claim_its_own_words_do_not_carry_is_dropped() {
    let (chosen, kept) = (chosen(), Kept::new());
    let mut wrong = gardener();
    wrong[0].1 = "The cook";
    wrong[1].1 = "He lied about the greenhouse.";
    let stand = Stand {
        answers: vec![gardener(), wrong],
        unsure: vec!["He lied about the greenhouse."],
        ..Stand::default()
    };
    let because = finished(1, 100);
    let asked = asked(&chosen, &kept, because);
    let creation = made("suspects");
    let ran = Made::run(&creation, "listen", &asked, &MadeUp::moonstone(120), Some(&stand)).unwrap();
    assert_eq!((ran.changes.len(), ran.asked, ran.refused), (1, 2, 1));
}

#[test]
fn the_assistant_sees_only_the_chapter_that_was_finished() {
    let (chosen, kept) = (chosen(), Kept::new());
    let stand = Stand::default();
    let because = finished(2, 200);
    Made::run(
        &made("suspects"),
        "listen",
        &asked(&chosen, &kept, because),
        &MadeUp::moonstone(220),
        Some(&stand),
    )
    .unwrap();
    assert_eq!(
        *stand.given.borrow(),
        ["The cousin swore she never left the drawing room."]
    );
}

#[test]
fn a_chapter_past_the_readers_place_is_never_given_away() {
    let (chosen, kept) = (chosen(), Kept::new());
    let stand = Stand::default();
    let because = finished(3, 300);
    let ran = Made::run(
        &made("suspects"),
        "listen",
        &asked(&chosen, &kept, because),
        &MadeUp::moonstone(220),
        Some(&stand),
    );
    assert_eq!(ran.unwrap().asked, 0);
    assert!(stand.given.borrow().is_empty());
}

#[test]
fn what_was_found_later_hides_when_the_reader_goes_back() {
    let creation = made("suspects");
    let chosen = chosen();
    let mut kept = Kept::new();
    let later = vec![
        ("name", "The gardener"),
        ("claim", "Now he says he was by the sands."),
        ("quote", "he had walked alone by the sands"),
    ];
    for (chapter, at, answer) in [(1, 100, gardener()), (3, 300, later)] {
        let stand = Stand {
            answers: vec![answer],
            ..Stand::default()
        };
        let because = finished(chapter, at);
        let ran = Made::run(
            &creation,
            "listen",
            &asked(&chosen, &kept, because),
            &MadeUp::moonstone(400),
            Some(&stand),
        );
        Made::keep(&creation, &mut kept, &ran.unwrap().changes);
    }
    let line = |shown: &[Shown]| match &shown[0] {
        Shown::Person { line, .. } => line.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(names(&paused(&kept, 400)), ["The gardener"]);
    assert_eq!(line(&paused(&kept, 400)), "Now he says he was by the sands.");
    assert_eq!(line(&paused(&kept, 150)), "He was in the greenhouse until dark.");
    assert_eq!(names(&paused(&kept, 0)), Vec::<&str>::new());
}

#[test]
fn a_claim_is_shown_with_the_words_it_comes_from() {
    let (creation, chosen) = (made("suspects"), chosen());
    let mut kept = Kept::new();
    let stand = Stand {
        answers: vec![gardener()],
        ..Stand::default()
    };
    let because = finished(1, 100);
    let ran = Made::run(
        &creation,
        "listen",
        &asked(&chosen, &kept, because),
        &MadeUp::moonstone(120),
        Some(&stand),
    )
    .unwrap();
    Made::keep(&creation, &mut kept, &ran.changes);
    let shown = paused(&kept, 120);
    let words = "he had been in the greenhouse until dark";
    assert!(matches!(&shown[0], Shown::Person { words: Some(found), .. } if found == words));
}

#[test]
fn another_book_is_left_alone() {
    let (chosen, kept) = (chosen(), Kept::new());
    let stand = Stand::default();
    let event = row(
        &[("book", Value::Book("b1".to_owned())), ("chapter", Value::Number(1))],
        &[],
    );
    let asked = asked(&chosen, &kept, Because::Event(event));
    let ran = Made::run(
        &made("suspects"),
        "listen",
        &asked,
        &MadeUp::moonstone(400),
        Some(&stand),
    )
    .unwrap();
    assert_eq!((ran.changes.len(), ran.asked), (0, 0));
}
