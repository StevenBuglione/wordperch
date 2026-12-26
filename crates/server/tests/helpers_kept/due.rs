use wordperch_helpers_api::{Cause, Edit, Ended, Fate, Helpers as _, Outcome, Refused, Settled, State, limits};

use crate::{DAY, FRIDAY_NOON, HOUR, Kept, LINE, PICK, fresh, keep, next, picked, press, said, set_zone, settle};

#[test]
fn a_kept_helper_is_due_at_the_readers_own_time() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    let line = keep(&db, "alice", LINE);
    assert_eq!(said(FRIDAY_NOON), "2025-12-26T12:00");
    assert_eq!(said(next(&db, &pick).at), "2025-12-28T16:00");
    assert_eq!(said(next(&db, &line).at), "2025-12-27T07:30");
    assert_eq!(Kept::due(&db, FRIDAY_NOON, 10).unwrap().len(), 0);
    let morning = next(&db, &line).at;
    assert_eq!(Kept::due(&db, morning, 10).unwrap(), [next(&db, &line)]);
    assert_eq!(Kept::due(&db, morning + 2 * DAY, 10).unwrap().len(), 2);
    assert_eq!(Kept::due(&db, morning + 2 * DAY, 1).unwrap().len(), 1);
}

#[test]
fn a_due_day_is_settled_once_even_when_the_server_stops_in_between() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    let due = next(&db, &pick);
    let cause = Cause::Time(due.clone());
    let first = settle(&db, &pick, &cause, picked("b1"), due.at + 5).unwrap();
    let Settled::Now { run, message, stopped } = first else {
        panic!("it had not run");
    };
    let message = message.unwrap();
    assert_eq!(
        (message.title.as_str(), message.body.as_str()),
        ("Sunday pick", "Tonight: b1.")
    );
    assert_eq!((message.book.as_deref(), stopped), (Some("b1"), false));
    let again = settle(&db, &pick, &cause, picked("b2"), due.at + 60).unwrap();
    assert_eq!(again, Settled::Before { run });
    assert_eq!(crate::books(&db, &pick), ["b1"]);
    assert_eq!(said(next(&db, &pick).at), "2026-01-04T16:00");
}

#[test]
fn a_night_off_runs_today_and_leaves_no_pile() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let back = next(&db, &line).at + 9 * DAY + 2 * HOUR;
    let due = next(&db, &line);
    assert_eq!(Kept::fate(&db, &due, back).unwrap(), Fate::Missed);
    settle(&db, &line, &Cause::Time(due), Outcome::Missed, back).unwrap();
    let today = next(&db, &line);
    assert_eq!(said(today.at), "2026-01-05T07:30");
    assert_eq!(Kept::fate(&db, &today, back).unwrap(), Fate::Run);
    settle(&db, &line, &Cause::Time(today), Outcome::Ran(Vec::new()), back).unwrap();
    assert_eq!(said(next(&db, &line).at), "2026-01-06T07:30");
    assert_eq!(Kept::due(&db, back, 10).unwrap().len(), 0);
    let ended: Vec<Ended> = Kept::runs(&db, "alice", &line.id)
        .unwrap()
        .iter()
        .map(|run| run.ended)
        .collect();
    assert_eq!(ended, [Ended::Nothing, Ended::Missed]);
}

#[test]
fn a_journey_never_does_a_day_twice() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let due = next(&db, &line);
    settle(&db, &line, &Cause::Time(due.clone()), Outcome::Ran(Vec::new()), due.at).unwrap();
    assert!(set_zone(&db, "alice", "Pacific/Honolulu", due.at + HOUR));
    let west = next(&db, &line);
    assert_eq!((west.day, west.at - due.at), (due.day + 1, DAY + 5 * HOUR));
    assert!(set_zone(&db, "alice", "Asia/Tokyo", due.at + 2 * HOUR));
    assert_eq!(next(&db, &line).day, due.day + 1);
    assert!(!set_zone(&db, "alice", "Middle-earth/Shire", due.at));
    assert_eq!(Kept::reader(&db, "alice").unwrap().zone.as_deref(), Some("Asia/Tokyo"));
}

#[test]
fn a_library_that_is_away_is_asked_again_later() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let other = keep(&db, "bob", LINE);
    let at = next(&db, &line).at;
    Kept::later(&db, "alice", at + limits::RETRY).unwrap();
    assert_eq!(Kept::due(&db, at, 10).unwrap(), [next(&db, &other)]);
    let again = Kept::due(&db, at + limits::RETRY, 10).unwrap();
    assert_eq!(again.len(), 2);
    assert!(again.contains(&next(&db, &line)));
}

#[test]
fn nothing_is_due_while_helpers_are_off_or_paused() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let due = next(&db, &line);
    let count = || Kept::due(&db, due.at, 10).unwrap().len();
    for off in [true, false] {
        Kept::turn_server(&db, off).unwrap();
        assert_eq!((count(), Kept::server_off(&db).unwrap()), (usize::from(!off), off));
    }
    for off in [true, false] {
        Kept::turn_reader(&db, "alice", off).unwrap();
        assert_eq!(
            (count(), Kept::reader(&db, "alice").unwrap().off),
            (usize::from(!off), off)
        );
    }
    Kept::edit(&db, "alice", &line.id, Edit::State(State::Paused), FRIDAY_NOON)
        .unwrap()
        .unwrap();
    assert_eq!((count(), Kept::next(&db, &line.id).unwrap()), (0, None));
    let refused = settle(&db, &line, &Cause::Time(due.clone()), Outcome::Ran(Vec::new()), due.at);
    assert_eq!(refused, Err(Refused::Changed));
    assert_eq!(
        settle(&db, &line, &press("p"), picked("b1"), due.at),
        Err(Refused::Changed)
    );
    let later = due.at + HOUR;
    Kept::edit(&db, "alice", &line.id, Edit::State(State::On), later)
        .unwrap()
        .unwrap();
    assert_eq!(said(next(&db, &line).at), "2025-12-28T07:30");
}
