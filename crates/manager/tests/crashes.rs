#![cfg(test)]

use workspace_hack as _;

mod common;

use common::{Build, Fault, Home, build, crashing, unsigned};
use wordperch_manager_api::{Manager as _, Step};

type Point = (Step, String);

fn started() -> Home {
    let home = Home::new();
    home.install(&build(1));
    home
}

fn update(home: &Home, to: &Build) {
    let bundle = home.bundle(to);
    drop(crashing(|| home.manager().update(&unsigned(&bundle), &())));
}

fn roll_back(home: &Home) {
    drop(crashing(|| home.manager().rollback(false, &())));
}

fn points(prepare: &dyn Fn() -> Home, change: &dyn Fn(&Home)) -> Vec<Point> {
    let home = prepare();
    home.forget_points();
    change(&home);
    let mut points = home.points();
    points.dedup();
    assert!(points.len() > 5, "{points:?}");
    points
}

type Recovery = fn(&Home);

fn every_crash(
    recover: Recovery,
    prepare: &dyn Fn() -> Home,
    change: &dyn Fn(&Home),
    check: &dyn Fn(&Home, &Point),
) -> Vec<Step> {
    let points = points(prepare, change);
    for point in &points {
        let home = prepare();
        home.crash_at(point);
        change(&home);
        recover(&home);
        check(&home, point);
        let next = home.manager().status().unwrap();
        assert!(next.operation.unwrap().finished, "{point:?}");
        assert!(!home.root().join("work").exists(), "{point:?}");
    }
    points.into_iter().map(|(step, _)| step).collect()
}

fn an_update_leaves_a_working_server_and_all_data(recover: Recovery, to: &Build) {
    let steps = every_crash(recover, &started, &|home| update(home, to), &|home, (step, point)| {
        let expected = if *step < Step::Switch { 1 } else { 2 };
        assert_eq!(home.running(), expected, "{step:?} {point}");
        assert_eq!((home.place(), home.sessions()), (40, 1), "{step:?} {point}");
    });
    for step in Step::UPDATE {
        assert!(steps.contains(&step), "{step:?} was never interrupted");
    }
}

fn a_failed_update_still_goes_back(recover: Recovery, fault: Fault) {
    let to = build(2).upgrading().with(fault);
    let steps = every_crash(recover, &started, &|home| update(home, &to), &|home, (step, point)| {
        assert_eq!(home.running(), 1, "{step:?} {point}");
        assert_eq!((home.place(), home.sessions()), (40, 1), "{step:?} {point}");
    });
    let back = if fault == Fault::NeverStarts {
        Step::Undo
    } else {
        Step::GoBack
    };
    assert!(steps.contains(&back));
}

fn a_rollback_finishes_and_keeps_new_writes(recover: Recovery, to: &Build) {
    let changed = to.newest != build(2).newest;
    let prepare = || {
        let home = started();
        update(&home, to);
        home.read_on(900);
        home
    };
    every_crash(recover, &prepare, &roll_back, &|home, (step, point)| {
        assert_eq!(home.running(), 1, "{step:?} {point}");
        assert_eq!(home.sessions(), 1, "{step:?} {point}");
        assert_eq!(home.place(), 900, "{step:?} {point}");
        if changed {
            let mut kept = std::fs::read_dir(home.root().join("kept")).unwrap();
            let folder = kept.next().unwrap().unwrap().path();
            let writes = std::fs::read_to_string(folder.join("writes.json")).unwrap();
            assert!(writes.contains("900"), "{step:?} {point}");
            assert!(folder.join("older.sqlite3").exists(), "{step:?} {point}");
        }
    });
}

fn an_update_after_going_back_brings_back_what_was_left_out(recover: Recovery) {
    let to = build(2).upgrading();
    for point in ["saved", "added", "returned"] {
        let home = Home::went_back_from_yearly_dates(&to);
        home.crash_at(&(Step::Keep, point.to_owned()));
        update(&home, &to);
        assert_eq!(home.yearly_dates().is_empty(), point == "saved", "{point}");
        recover(&home);
        assert!(home.manager().status().unwrap().operation.unwrap().finished, "{point}");
        assert_eq!(
            (home.running(), home.yearly_dates()),
            (2, vec!["fair".to_owned()]),
            "{point}"
        );
    }
}

fn a_failed_rollback_returns_to_the_newer_version(recover: Recovery) {
    let prepare = || {
        let home = started();
        update(&home, &build(2).upgrading());
        home.read_on(900);
        home.breaks(1);
        home
    };
    let steps = every_crash(recover, &prepare, &roll_back, &|home, (step, point)| {
        assert_eq!((home.running(), home.place()), (2, 900), "{step:?} {point}");
    });
    assert!(steps.contains(&Step::Undo));
}

macro_rules! at_every_step {
    ($recovery:ident, $recover:expr) => {
        mod $recovery {
            use super::*;

            #[test]
            fn an_update_with_the_same_database() {
                an_update_leaves_a_working_server_and_all_data($recover, &build(2));
            }

            #[test]
            fn an_update_that_changes_the_database() {
                an_update_leaves_a_working_server_and_all_data($recover, &build(2).upgrading());
            }

            #[test]
            fn an_update_after_going_back() {
                an_update_after_going_back_brings_back_what_was_left_out($recover);
            }

            #[test]
            fn an_update_that_stops_on_the_real_data() {
                a_failed_update_still_goes_back($recover, Fault::StopsOnTheRealData);
            }

            #[test]
            fn an_update_that_fails_its_rehearsal() {
                a_failed_update_still_goes_back($recover, Fault::NeverStarts);
            }

            #[test]
            fn a_rollback_with_the_same_database() {
                a_rollback_finishes_and_keeps_new_writes($recover, &build(2));
            }

            #[test]
            fn a_rollback_that_puts_back_the_database() {
                a_rollback_finishes_and_keeps_new_writes($recover, &build(2).upgrading());
            }

            #[test]
            fn a_rollback_that_fails() {
                a_failed_rollback_returns_to_the_newer_version($recover);
            }
        }
    };
}

at_every_step!(killed, Home::updater_restarts);
at_every_step!(without_power, Home::power_returns);
