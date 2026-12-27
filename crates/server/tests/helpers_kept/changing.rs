use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_helpers_api::{Edit, Helpers as _, New, Refused, State, limits};

use crate::{FRIDAY_NOON, Kept, PICK, books, fresh, keep, next, picked, press, said, settle};

#[test]
fn a_changed_word_moves_the_time_and_can_be_changed_back() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    settle(&db, &pick, &press("one"), picked("b1"), FRIDAY_NOON).unwrap();
    let mut chosen = pick.chosen.clone();
    let place = "rules.pick.when.0.time.day";
    let file = Made::turned(PICK, &mut chosen, place, "friday").unwrap();
    let edit = |edit| Kept::edit(&db, "alice", &pick.id, edit, FRIDAY_NOON).unwrap();
    let words = Edit::Words {
        file: &file,
        chosen: &chosen,
    };
    let changed = edit(words).unwrap();
    assert_eq!(edit(words).unwrap().version, 2);
    assert_eq!(said(next(&db, &changed).at), "2025-12-26T16:00");
    assert_eq!(books(&db, &pick), ["b1"]);
    let old = settle(&db, &pick, &press("two"), picked("b2"), FRIDAY_NOON);
    assert_eq!(old, Err(Refused::Changed));
    let back = edit(Edit::Back(1)).unwrap();
    assert_eq!((back.version, back.file.as_str()), (3, PICK));
    assert_eq!(said(next(&db, &back).at), "2025-12-28T16:00");
    assert_eq!(edit(Edit::Back(9)), Err(Refused::Gone));
    let broken = Edit::Words {
        file: "{}",
        chosen: &chosen,
    };
    assert_eq!(edit(broken), Err(Refused::Unreadable));
    let versions = Kept::versions(&db, "alice", &pick.id).unwrap();
    assert_eq!(versions.iter().map(|old| old.version).collect::<Vec<i64>>(), [3, 2, 1]);
}

#[test]
fn a_paused_one_stays_paused_when_a_word_changes() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    let edit = |edit| Kept::edit(&db, "alice", &pick.id, edit, FRIDAY_NOON).unwrap().unwrap();
    edit(Edit::State(State::Paused));
    let file = PICK.replace("16:00", "17:00");
    let changed = edit(Edit::Words {
        file: &file,
        chosen: &pick.chosen,
    });
    assert_eq!(
        (changed.state, Kept::next(&db, &pick.id).unwrap()),
        (State::Paused, None)
    );
    assert!(edit(Edit::OnTv(true)).on_tv);
}

#[test]
fn a_reader_has_room_for_fifty_and_twenty_versions() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    for minute in 10..40 {
        let file = PICK.replace("16:00", &format!("16:{minute}"));
        let words = Edit::Words {
            file: &file,
            chosen: &pick.chosen,
        };
        Kept::edit(&db, "alice", &pick.id, words, FRIDAY_NOON).unwrap().unwrap();
    }
    assert_eq!(Kept::versions(&db, "alice", &pick.id).unwrap().len(), 20);
    for _ in 1..limits::HELPERS {
        keep(&db, "alice", PICK);
    }
    let new = New {
        principal: "alice",
        example: None,
        file: PICK,
        chosen: &pick.chosen,
        on_tv: false,
        operation: "one more",
        now: FRIDAY_NOON,
    };
    assert_eq!(Kept::keep(&db, &new).unwrap(), Err(Refused::TooMany));
}
