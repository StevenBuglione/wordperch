use std::collections::BTreeMap;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::format::Place;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Because, Change, Kept, Screen, Shown, Stopped};

use crate::library::{MadeUp, Stand, asked, pressed, text};
use crate::made;

const NOBODY: Option<&Stand> = None;

fn picked(changes: &[Change]) -> Value {
    changes
        .iter()
        .find_map(|change| match change {
            Change::Put { row, .. } => row.get("book").cloned(),
            _ => None,
        })
        .unwrap()
}

#[test]
fn it_picks_an_unread_book_that_fits_the_evening() {
    let creation = made("sunday-pick");
    let (chosen, kept) = (Made::starts(&creation), Kept::new());
    let library = MadeUp::evening();
    let asked = asked(&chosen, &kept, Because::Time);
    let first = Made::run(&creation, "pick", &asked, &library, NOBODY).unwrap();
    let again = Made::run(&creation, "pick", &asked, &library, NOBODY).unwrap();
    assert_eq!(first, again);
    let fits = ["b1", "b3", "b5"].map(|id| Value::Book(id.to_owned()));
    assert!(fits.contains(&picked(&first.changes)));
    assert!(matches!(&first.changes[1], Change::Message(said) if said.starts_with("Tonight: ")));
    assert!(kept.is_empty());
}

#[test]
fn it_never_picks_the_same_book_twice() {
    let creation = made("sunday-pick");
    let chosen = Made::starts(&creation);
    let library = MadeUp::evening();
    let mut kept = Kept::new();
    let mut seen = Vec::new();
    for _ in 0..3 {
        let ran = Made::run(
            &creation,
            "pick",
            &asked(&chosen, &kept, pressed(None, &[])),
            &library,
            NOBODY,
        )
        .unwrap();
        assert_eq!(ran.changes.len(), 1);
        seen.push(picked(&ran.changes));
        Made::keep(&creation, &mut kept, &ran.changes);
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3);
    let ran = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &library,
        NOBODY,
    )
    .unwrap();
    assert_eq!(ran.changes, []);
}

#[test]
fn a_run_can_be_undone() {
    let creation = made("sunday-pick");
    let chosen = Made::starts(&creation);
    let mut kept = Kept::new();
    let ran = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &MadeUp::evening(),
        NOBODY,
    )
    .unwrap();
    let before = Made::keep(&creation, &mut kept, &ran.changes);
    assert_eq!(kept["picks"].len(), 1);
    assert_eq!(Made::undo(&mut kept, before), Vec::<String>::new());
    assert_eq!(kept["picks"].len(), 0);
}

#[test]
fn undo_leaves_what_changed_since() {
    let creation = made("sunday-pick");
    let chosen = Made::starts(&creation);
    let mut kept = Kept::new();
    let ran = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &MadeUp::evening(),
        NOBODY,
    )
    .unwrap();
    let before = Made::keep(&creation, &mut kept, &ran.changes);
    let row = kept.get_mut("picks").unwrap().first_mut().unwrap();
    row.values.insert("day".to_owned(), Value::Day(1));
    assert_eq!(Made::undo(&mut kept, before), ["picks"]);
    assert_eq!(kept["picks"].len(), 1);
}

#[test]
fn home_shows_the_latest_and_keeps_its_button_when_empty() {
    let creation = made("sunday-pick");
    let chosen = Made::starts(&creation);
    let mut kept = Kept::new();
    let library = MadeUp::evening();
    let shown = Made::show(
        &creation,
        Place::Home,
        &asked(&chosen, &kept, Because::Looking),
        &library,
    )
    .unwrap();
    assert_eq!(
        shown,
        [
            Shown::Empty("Your next book for a Sunday evening will be here.".to_owned()),
            Shown::Button("pick".to_owned())
        ]
    );
    let ran = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &library,
        NOBODY,
    )
    .unwrap();
    Made::keep(&creation, &mut kept, &ran.changes);
    let shown = Made::show(
        &creation,
        Place::Home,
        &asked(&chosen, &kept, Because::Looking),
        &library,
    )
    .unwrap();
    assert!(matches!(&shown[0], Shown::Book { note: Some(note), .. } if note == "For this evening"));
}

#[test]
fn a_shared_tv_shows_nothing_until_the_reader_agrees() {
    let creation = made("sunday-pick");
    let (chosen, kept) = (Made::starts(&creation), Kept::new());
    let mut looking = asked(&chosen, &kept, Because::Looking);
    looking.screen = Screen::SharedTv { agreed: false };
    assert_eq!(
        Made::show(&creation, Place::Home, &looking, &MadeUp::evening()),
        Ok(Vec::new())
    );
    looking.screen = Screen::SharedTv { agreed: true };
    assert_eq!(
        Made::show(&creation, Place::Home, &looking, &MadeUp::evening())
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_shelf_that_is_gone_stops_it_at_that_word() {
    let creation = made("sunday-pick");
    let mut chosen: BTreeMap<String, Value> = Made::starts(&creation);
    chosen.insert("shelf".to_owned(), text("Short ones"));
    let library = MadeUp {
        gone: vec![text("Short ones")],
        ..MadeUp::evening()
    };
    let kept = Kept::new();
    let stopped = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &library,
        NOBODY,
    );
    assert_eq!(stopped, Err(Stopped::ChooseAgain("shelf".to_owned())));
}
