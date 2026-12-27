use rusqlite::Connection;
use wordperch_creations_api::run::Change;
use wordperch_helpers_api::{
    Because, Cause, Edit, Happened, Helper, Helpers as _, Outcome, Refused, Settled, State, Undo,
};
use wordperch_library::events::{BOOK_ADDED, BOOK_FINISHED, Event, emit, emit_to_all};

use crate::{DAY, FRIDAY_NOON, Kept, PICK, fresh, keep, picked, settle};

const ORDER: &str = include_str!("../../../../tests/fixtures/creations/reading-order.json");
const KEEPER: &str = include_str!("../../../../tests/fixtures/creations/keep-finished.json");
const WRITERS: &str = include_str!("../../../../tests/fixtures/creations/writers-i-like.json");

fn finish(db: &Connection, reader: &str, subject: &str) {
    let event = Event {
        principal: reader,
        kind: BOOK_FINISHED,
        subject,
        book: "b1",
        data: "{}",
    };
    emit(db, event, FRIDAY_NOON).unwrap();
}

fn heard(db: &Connection) -> Vec<Happened> {
    Kept::happened(db, FRIDAY_NOON, 1_000).unwrap()
}

fn tell(db: &Connection, helper: &Helper, happened: &Happened, outcome: Outcome) -> Result<Settled, Refused> {
    settle(db, helper, &Cause::Event(happened.clone()), outcome, FRIDAY_NOON)
}

#[test]
fn only_a_helper_that_waits_for_it_hears_what_happened_and_hears_it_once() {
    let db = fresh();
    keep(&db, "alice", PICK);
    let order = keep(&db, "alice", ORDER);
    keep(&db, "bob", ORDER);
    finish(&db, "alice", "b1@1");
    finish(&db, "alice", "b1@1");
    let all = heard(&db);
    assert_eq!(all.len(), 1);
    assert_eq!((&all[0].helper, all[0].book.as_str()), (&order.id, "b1"));
    assert!(matches!(
        tell(&db, &order, &all[0], picked("b2")),
        Ok(Settled::Now { .. })
    ));
    assert_eq!(heard(&db).len(), 0);
    finish(&db, "alice", "b1@1");
    let again = heard(&db);
    assert!(matches!(
        tell(&db, &order, &again[0], picked("b2")),
        Ok(Settled::Before { .. })
    ));
    let runs = Kept::runs(&db, "alice", &order.id).unwrap();
    assert_eq!((runs.len(), runs[0].because), (1, Because::Event));
    assert_eq!(heard(&db).len(), 0);
}

#[test]
fn a_book_put_in_a_collection_is_remembered_and_given_back_once() {
    let db = fresh();
    db.execute(
        "INSERT INTO reader_shelf(id, principal_id, kind, name, position, created_at, updated_at)
         VALUES('finished-ones', 'alice', 'collection', 'Finished', 1, 1, 1)",
        [],
    )
    .unwrap();
    let keeper = keep(&db, "alice", KEEPER);
    finish(&db, "alice", "b1@1");
    let put = Outcome::Ran(vec![Change::Shelve {
        shelf: "finished-ones".to_owned(),
        book: "b1".to_owned(),
    }]);
    let settled = tell(&db, &keeper, &heard(&db)[0], put).unwrap();
    assert!(matches!(
        &settled,
        Settled::Now {
            message: None,
            stopped: false,
            ..
        }
    ));
    let runs = Kept::runs(&db, "alice", &keeper.id).unwrap();
    assert_eq!(
        (runs[0].undo, runs[0].books.as_slice()),
        (Undo::Possible, &["b1".to_owned()][..])
    );
    let undo = |reader: &str| Kept::undo(&db, reader, &keeper.id, &runs[0].id, FRIDAY_NOON).unwrap();
    assert_eq!(undo("bob"), Err(Refused::Gone));
    let shelved = undo("alice").unwrap().shelved;
    assert_eq!(
        (shelved[0].shelf.as_str(), shelved[0].book.as_str()),
        ("finished-ones", "b1")
    );
    assert_eq!(undo("alice").unwrap().shelved, []);
    assert_eq!(Kept::runs(&db, "alice", &keeper.id).unwrap()[0].undo, Undo::Done);
}

#[test]
fn a_new_book_reaches_everyone_who_waits_for_one() {
    let db = fresh();
    for reader in ["alice", "bob"] {
        keep(&db, reader, WRITERS);
    }
    keep(&db, "carol", ORDER);
    emit_to_all(&db, BOOK_ADDED, "b9", "b9", FRIDAY_NOON).unwrap();
    let readers: Vec<String> = heard(&db).into_iter().map(|one| one.principal).collect();
    assert_eq!(readers, ["alice", "bob"]);
}

#[test]
fn what_changes_nothing_leaves_no_run_behind() {
    let db = fresh();
    let order = keep(&db, "alice", ORDER);
    finish(&db, "alice", "b1@1");
    let quiet = tell(&db, &order, &heard(&db)[0], Outcome::Ran(Vec::new()));
    assert_eq!(quiet, Ok(Settled::Quiet));
    assert_eq!(heard(&db).len(), 0);
    assert_eq!(Kept::runs(&db, "alice", &order.id).unwrap().len(), 0);
}

#[test]
fn a_paused_helper_hears_nothing_and_nothing_waits_for_it() {
    let db = fresh();
    let order = keep(&db, "alice", ORDER);
    let turn = |state| Kept::edit(&db, "alice", &order.id, Edit::State(state), FRIDAY_NOON).unwrap();
    finish(&db, "alice", "b1@1");
    turn(State::Paused).unwrap();
    finish(&db, "alice", "b1@2");
    assert_eq!(heard(&db).len(), 0);
    turn(State::On).unwrap();
    assert_eq!(heard(&db).len(), 0);
    finish(&db, "alice", "b1@3");
    assert_eq!(heard(&db).len(), 1);
}

#[test]
fn what_happened_is_kept_while_its_helper_is_being_changed() {
    let db = fresh();
    let order = keep(&db, "alice", ORDER);
    finish(&db, "alice", "b1@1");
    let happened = heard(&db).remove(0);
    let changed = Helper {
        version: order.version + 1,
        ..order.clone()
    };
    assert_eq!(tell(&db, &changed, &happened, picked("b2")), Err(Refused::Changed));
    assert_eq!(heard(&db), [happened]);
}

#[test]
fn a_flood_of_new_books_stops_at_a_hundred_a_day_and_leaves_none_waiting() {
    let db = fresh();
    let writers = keep(&db, "alice", WRITERS);
    for nth in 0..103 {
        let book = format!("b{nth}");
        emit_to_all(&db, BOOK_ADDED, &book, &book, FRIDAY_NOON).unwrap();
    }
    let ends: Vec<bool> = heard(&db)
        .iter()
        .map(|happened| tell(&db, &writers, happened, picked(&happened.book)).is_ok())
        .collect();
    assert_eq!(ends.iter().filter(|done| **done).count(), 100);
    assert_eq!(heard(&db).len(), 0);
}

#[test]
fn a_library_that_is_away_puts_it_off_and_helpers_turned_off_hear_nothing() {
    let db = fresh();
    keep(&db, "alice", ORDER);
    finish(&db, "alice", "b1@1");
    Kept::later(&db, "alice", FRIDAY_NOON + 300).unwrap();
    assert_eq!(heard(&db).len(), 0);
    assert_eq!(Kept::happened(&db, FRIDAY_NOON + 300, 10).unwrap().len(), 1);
    Kept::turn_reader(&db, "alice", true).unwrap();
    assert_eq!(Kept::happened(&db, FRIDAY_NOON + DAY, 10).unwrap().len(), 0);
}
