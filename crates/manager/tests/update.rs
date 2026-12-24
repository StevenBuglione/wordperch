#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::sync::Mutex;

use common::{Fault, Home, build, unsigned};
use wordperch_manager::Lock;
use wordperch_manager_api::{Code, Manager as _, Outcome, Progress, Service, Step, Watch};

#[derive(Default)]
struct Heard(Mutex<Vec<Step>>);

impl Watch for Heard {
    fn told(&self, progress: &Progress) {
        self.0.lock().unwrap().push(progress.step);
    }
}

fn names(home: &Home, folder: &str) -> usize {
    fs::read_dir(home.root().join(folder)).unwrap().count()
}

#[test]
fn an_update_runs_every_step_and_keeps_everything() {
    let home = Home::new();
    home.install(&build(1));
    let heard = Heard::default();
    let change = home
        .manager()
        .update(&unsigned(&home.bundle(&build(2).upgrading())), &heard)
        .unwrap();
    assert_eq!(change.outcome, Outcome::Updated);
    assert_eq!((change.from.unwrap().build, change.to.unwrap().build), (1, 2));
    let mut every = Step::UPDATE.to_vec();
    every.push(Step::Done);
    assert_eq!(*heard.0.lock().unwrap(), every);
    assert_eq!(home.running(), 2);
    assert_eq!((home.place(), home.sessions()), (40, 1));
    assert_eq!(fs::read_to_string(home.root().join("data/key.tink")).unwrap(), "key");
    assert!(
        !home.root().join("work").exists(),
        "the copy that was tried is gone, with its key"
    );
    let status = home.manager().status().unwrap();
    assert_eq!(status.previous.unwrap().build, 1);
    assert_eq!(
        fs::read_to_string(home.root().join("manager/current/wordperch-manager")).unwrap(),
        "manager 2"
    );
}

#[test]
fn only_what_a_rollback_needs_stays() {
    let home = Home::new();
    home.install(&build(1));
    for number in 2..6 {
        home.manager()
            .update(&unsigned(&home.bundle(&build(number))), &())
            .unwrap();
    }
    assert_eq!(home.running(), 5);
    assert_eq!(names(&home, "releases"), 2);
    assert_eq!(names(&home, "backups"), 2);
    assert_eq!(names(&home, "manager"), 2, "one manager and the link to it");
}

#[test]
fn a_version_that_fails_its_rehearsal_never_stops_the_server() {
    for fault in [Fault::NeverStarts, Fault::LosesPlaces] {
        let home = Home::new();
        home.install(&build(1));
        home.forget_points();
        let broken = build(2).upgrading().with(fault);
        let problem = home
            .manager()
            .update(&unsigned(&home.bundle(&broken)), &())
            .unwrap_err();
        assert_eq!(problem.code, Code::RehearsalFailed, "{problem:?}");
        assert_eq!(problem.details.step, Some(Step::Rehearse));
        assert!(!home.points().iter().any(|(step, _)| *step == Step::Stop));
        assert_eq!((home.running(), home.place()), (1, 40));
        assert_eq!((names(&home, "releases"), names(&home, "backups")), (1, 0));
    }
}

#[test]
fn a_version_that_does_not_work_goes_back_by_itself_even_after_a_database_change() {
    for fault in [Fault::StopsOnTheRealData, Fault::NeverReady] {
        for changed in [false, true] {
            let home = Home::new();
            home.install(&build(1));
            let broken = build(2).with(fault);
            let broken = if changed { broken.upgrading() } else { broken };
            let problem = home
                .manager()
                .update(&unsigned(&home.bundle(&broken)), &())
                .unwrap_err();
            assert_eq!(problem.code, Code::UpdateWentBack, "{problem:?}");
            assert_eq!(problem.code.exit().status(), 6);
            assert_eq!(problem.details.running.as_ref().unwrap().build, 1);
            assert_eq!((home.running(), home.place(), home.sessions()), (1, 40, 1));
            let status = home.manager().status().unwrap();
            assert_eq!(status.went_back_from.unwrap().build, 2);
            assert_eq!(names(&home, "releases"), 1);
        }
    }
}

#[test]
fn both_versions_failing_is_said_plainly_and_loses_nothing() {
    let home = Home::new();
    home.install(&build(1));
    home.breaks(1);
    let broken = build(2).upgrading().with(Fault::StopsOnTheRealData);
    let problem = home
        .manager()
        .update(&unsigned(&home.bundle(&broken)), &())
        .unwrap_err();
    assert_eq!(problem.code, Code::ServerDown);
    assert!(problem.needs_person);
    assert_eq!(home.place(), 40);
}

#[test]
fn a_stopped_server_is_stopped_after_its_update() {
    let home = Home::new();
    home.install(&build(1));
    home.manager().update(&unsigned(&home.bundle(&build(2))), &()).unwrap();
    home.manager().stop(false).unwrap();
    home.manager().update(&unsigned(&home.bundle(&build(3))), &()).unwrap();
    let status = home.manager().status().unwrap();
    assert_eq!((status.service, status.release.unwrap().build), (Service::Stopped, 3));
}

#[test]
fn one_change_runs_at_a_time() {
    let home = Home::new();
    home.install(&build(1));
    let bundle = unsigned(&home.bundle(&build(2)));
    let held = Lock::alone(&home.root().join("lock")).unwrap().unwrap();
    for problem in [
        home.manager().update(&bundle, &()).unwrap_err(),
        home.manager().stop(false).unwrap_err(),
        home.manager().rollback(false, &()).unwrap_err(),
        home.manager()
            .uninstall(&wordperch_manager_api::Removal::default())
            .unwrap_err(),
        home.manager()
            .server_command(&["admin".into(), "claim".into()])
            .unwrap_err(),
    ] {
        assert_eq!(problem.code, Code::Busy);
        assert!(problem.safe_to_retry);
    }
    assert!(home.manager().status().unwrap().installed, "looking is always possible");
    drop(held);
    home.manager().update(&bundle, &()).unwrap();
    assert_eq!(home.manager().status().unwrap().service, Service::Running);
}
