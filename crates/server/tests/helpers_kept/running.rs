use wordperch_helpers_api::{
    Because, Cause, Due, Edit, Ended, Helpers as _, Outcome, Refused, Settled, State, Undo, Undone, limits,
};

use crate::{DAY, FRIDAY_NOON, Kept, LINE, PICK, books, fresh, keep, next, picked, press, settle};

fn told(settled: &Settled) -> bool {
    matches!(settled, Settled::Now { message: Some(_), .. })
}

#[test]
fn a_press_happens_once_and_can_be_taken_back() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    settle(&db, &pick, &press("one"), picked("b1"), FRIDAY_NOON).unwrap();
    let second = settle(&db, &pick, &press("two"), picked("b2"), FRIDAY_NOON + 1).unwrap();
    let Settled::Now { run, .. } = second.clone() else {
        panic!("it had not run");
    };
    let repeat = settle(&db, &pick, &press("two"), picked("b3"), FRIDAY_NOON + 2).unwrap();
    assert_eq!(repeat, Settled::Before { run: run.clone() });
    assert_eq!(books(&db, &pick), ["b1", "b2"]);
    let runs = Kept::runs(&db, "alice", &pick.id).unwrap();
    assert_eq!(
        (runs.len(), runs[0].undo, runs[0].because),
        (2, Undo::Possible, Because::Press)
    );
    assert_eq!(runs[0].books, ["b2"]);
    let undo = |reader: &str| Kept::undo(&db, reader, &pick.id, &run, FRIDAY_NOON + 3).unwrap();
    assert_eq!(undo("bob"), Err(Refused::Gone));
    assert_eq!(undo("alice"), Ok(Undone::default()));
    assert_eq!(undo("alice"), Ok(Undone::default()));
    assert_eq!(books(&db, &pick), ["b1"]);
    assert_eq!(Kept::runs(&db, "alice", &pick.id).unwrap()[0].undo, Undo::Done);
}

#[test]
fn a_day_brings_no_more_messages_than_agreed() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    let first = next(&db, &pick);
    let timed = |book: &str, later: i64| {
        db.execute("UPDATE helper_due SET next_at=next_at+?", [later]).unwrap();
        let due = next(&db, &pick);
        let again = Due { day: first.day, ..due };
        told(&settle(&db, &pick, &Cause::Time(again), picked(book), first.at).unwrap())
    };
    assert!(timed("b1", 1));
    assert!(!timed("b2", 2));
    let runs = Kept::runs(&db, "alice", &pick.id).unwrap();
    assert_eq!((runs[0].message.as_deref(), runs[0].told), (Some("Today: b2."), false));
    let more = Kept::edit(&db, "alice", &pick.id, Edit::Messages(9), first.at)
        .unwrap()
        .unwrap();
    assert_eq!(more.messages, limits::MESSAGES);
    assert!(timed("b3", 3));
    assert!(!told(
        &settle(&db, &pick, &press("1"), picked("b4"), first.at + DAY).unwrap()
    ));
}

#[test]
fn a_missing_word_is_asked_for_once() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let mut asked = Vec::new();
    for _ in 0..3 {
        let due = next(&db, &line);
        let waiting = Outcome::Waiting("Which collection now?".to_owned());
        asked.push(told(
            &settle(&db, &line, &Cause::Time(due.clone()), waiting, due.at).unwrap(),
        ));
    }
    assert_eq!(asked, [true, false, false]);
    assert_eq!(Kept::one(&db, "alice", &line.id).unwrap().unwrap().state, State::On);
}

#[test]
fn three_failures_in_a_row_stop_it_and_a_new_word_starts_it() {
    let db = fresh();
    let line = keep(&db, "alice", LINE);
    let run = |outcome: Outcome| {
        let due = next(&db, &line);
        match settle(&db, &line, &Cause::Time(due.clone()), outcome, due.at).unwrap() {
            Settled::Now { stopped, .. } => stopped,
            Settled::Before { .. } | Settled::Quiet => panic!("it had not run"),
        }
    };
    let failed = || Outcome::Failed;
    assert_eq!(
        [run(failed()), run(failed()), run(Outcome::Ran(Vec::new()))],
        [false; 3]
    );
    assert_eq!([run(failed()), run(failed()), run(failed())], [false, false, true]);
    let stopped = Kept::one(&db, "alice", &line.id).unwrap().unwrap();
    assert_eq!(
        (stopped.state, Kept::next(&db, &line.id).unwrap()),
        (State::Stopped, None)
    );
    let file = LINE.replace("07:30", "08:00");
    let words = Edit::Words {
        file: &file,
        chosen: &line.chosen,
    };
    let again = Kept::edit(&db, "alice", &line.id, words, FRIDAY_NOON).unwrap().unwrap();
    assert_eq!((again.state, again.version), (State::On, 2));
    assert!(Kept::next(&db, &line.id).unwrap().is_some());
}

#[test]
fn a_day_has_room_for_a_hundred_runs_and_the_history_for_a_hundred() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    let empty = || Outcome::Ran(Vec::new());
    for run in 0..limits::RUNS_A_DAY {
        settle(&db, &pick, &press(&run.to_string()), empty(), FRIDAY_NOON).unwrap();
    }
    assert_eq!(
        settle(&db, &pick, &press("more"), empty(), FRIDAY_NOON),
        Err(Refused::Enough)
    );
    settle(&db, &pick, &press("tomorrow"), picked("b1"), FRIDAY_NOON + DAY).unwrap();
    let runs = Kept::runs(&db, "alice", &pick.id).unwrap();
    assert_eq!((runs.len(), runs[0].ended), (100, Ended::Done));
    settle(&db, &pick, &press("spring"), empty(), FRIDAY_NOON + 92 * DAY).unwrap();
    assert_eq!(Kept::runs(&db, "alice", &pick.id).unwrap().len(), 1);
    let usage = Kept::usage(&db, FRIDAY_NOON).unwrap();
    assert_eq!((usage.readers, usage.helpers, usage.runs, usage.took_ms), (1, 1, 1, 12));
}
