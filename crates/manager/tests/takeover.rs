#![cfg(test)]

use workspace_hack as _;

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::old::{ADDRESS, LAST_PLACE};
use common::{Build, Fault, Home, build, crashing};
use wordperch_manager_api::{Code, Manager as _, Outcome, Step};

fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut left = vec![folder.to_owned()];
    while let Some(next) = left.pop() {
        for entry in fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().display().to_string();
                found.insert(name, fs::read(path).unwrap());
            }
        }
    }
    found.retain(|name, _| !name.ends_with("schema.lock") && !name.ends_with(".sqlite3"));
    found
}

fn taken(home: &Home) {
    home.takeover(&build(2).upgrading(), false).unwrap();
}

fn only_the_old_one_runs(home: &Home, why: &str) {
    assert!(home.old_runs(), "{why}");
    assert_eq!(home.old_starts_alone(), (true, true), "{why}");
    assert!(!home.is_enabled(), "{why}");
    assert!(!home.manager().status().unwrap().installed, "{why}");
    assert!(!home.root().join("data").exists(), "{why}");
}

#[test]
fn a_preview_says_what_happens_and_changes_nothing() {
    let home = Home::with_an_old_server();
    let before = files(home.folder.path());
    let change = home.takeover(&build(2), true).unwrap();
    assert_eq!(change.outcome, Outcome::Planned);
    let plan = change.plan.join("\n");
    assert!(
        plan.contains("WORDPERCH_CLAUDE_PROGRAM, WORDPERCH_PUBLIC_ORIGIN"),
        "{plan}"
    );
    assert!(!plan.contains(ADDRESS), "settings are named, never shown: {plan}");
    assert!(!home.root().exists());
    let mut after = files(home.folder.path());
    after.retain(|name, _| !name.starts_with("tree-") && !name.starts_with("bundle-") && name != "manager-program");
    assert_eq!(after, before);
    assert!(home.old_runs());
}

#[test]
fn a_takeover_moves_everything_and_the_old_server_cannot_start_beside_it() {
    let home = Home::with_an_old_server();
    let before = files(&home.stable());
    home.someone_reads_at(Step::Copy, "copied");
    let change = home.takeover(&build(2).upgrading(), false).unwrap();
    assert_eq!(change.outcome, Outcome::TookOver);
    let key = home.root().join("data/key.tink").display().to_string();
    assert!(
        change.notes.iter().any(|note| note.message.contains(&key)),
        "{:?}",
        change.notes
    );
    assert_eq!(change.address.as_deref(), Some("https://books.example.com/reader/"));
    assert_eq!(home.running(), 2);
    assert_eq!(home.place(), LAST_PLACE, "what a reader did during the copy came along");
    assert_eq!(home.sessions(), 1);
    let data = home.root().join("data");
    assert_eq!(
        fs::read(data.join("programs/claude_program/claude")).unwrap(),
        b"claude"
    );
    assert_eq!(fs::read(data.join("assets/originals/lantern.epub")).unwrap(), b"a book");
    assert_eq!(fs::read(data.join("plugins/clock.wasm")).unwrap(), b"clock");
    let settings = fs::read_to_string(home.root().join("settings.env")).unwrap();
    assert!(
        !settings.contains("NIGHTLY"),
        "the new server makes its own backups: {settings}"
    );
    assert_eq!(files(&home.stable()), before, "the old folder stays as it was");
    assert_eq!(home.old_starts_alone(), (false, false));
    home.power_returns();
    assert!(!home.old_runs());
    assert_eq!(home.running(), 2);
    let again = home.takeover(&build(2).upgrading(), false).unwrap();
    assert_eq!(again.outcome, Outcome::AlreadyInstalled);
}

#[test]
fn what_cannot_work_is_refused_before_anything_changes() {
    let home = Home::with_an_old_server();
    home.programs_dont_start("No such file or directory");
    for dry_run in [true, false] {
        let problem = home.takeover(&build(2), dry_run).unwrap_err();
        assert_eq!(problem.code, Code::ProgramsDontStart);
        assert!(problem.cause.contains("programs.nix-ld.enable"));
        only_the_old_one_runs(&home, "the programs don't start");
    }
    let home = Home::with_an_old_server();
    fs::write(home.stable().join("start"), "exec server").unwrap();
    assert_eq!(
        home.takeover(&build(2), false).unwrap_err().code,
        Code::OldServerRefused
    );
    let home = Home::with_an_old_server();
    fs::create_dir_all(home.root().join("data")).unwrap();
    assert_eq!(home.takeover(&build(2), false).unwrap_err().code, Code::FolderRefused);
    let home = Home::with_an_old_server();
    assert_eq!(home.takeover(&build(0), false).unwrap_err().code, Code::BundleOlder);
}

#[test]
fn a_failed_takeover_leaves_the_old_server_running() {
    for fault in [
        Fault::NeverStarts,
        Fault::StopsOnTheRealData,
        Fault::NeverReady,
        Fault::LosesPlaces,
    ] {
        let home = Home::with_an_old_server();
        let problem = home.takeover(&build(2).upgrading().with(fault), false).unwrap_err();
        assert_eq!(problem.code, Code::TakeoverUndone, "{fault:?}: {problem}");
        only_the_old_one_runs(&home, &format!("{fault:?}"));
        assert_eq!(home.old_place(), 40);
        taken(&home);
        assert_eq!(home.running(), 2, "after {fault:?} a good bundle can still take over");
    }
}

type Recovery = (&'static str, fn(&Home));

const KILLED: Recovery = ("killed", |home| home.updater_restarts());
const WITHOUT_POWER: Recovery = ("without power", |home| home.power_returns());

fn crash_points(prepare: &dyn Fn() -> Home, change: &dyn Fn(&Home)) -> Vec<(Step, String)> {
    let home = prepare();
    home.forget_points();
    change(&home);
    let mut points = home.points();
    points.dedup();
    points
}

fn attempt(home: &Home, to: &Build) {
    let _ended = crashing(|| home.takeover(to, false).is_ok());
}

fn a_takeover_stopped_anywhere_ends_with_one_whole_server((how, recover): Recovery) {
    let to = build(2).upgrading();
    let points = crash_points(&Home::with_an_old_server, &|home| attempt(home, &to));
    for step in Step::TAKEOVER {
        assert!(
            points.iter().any(|(at, _)| *at == step),
            "{step:?} was never interrupted"
        );
    }
    for point in &points {
        let why = format!("{how} at {point:?}");
        let home = Home::with_an_old_server();
        home.crash_at(point);
        attempt(&home, &to);
        recover(&home);
        if point.0 >= Step::Switch && point.1 != "entered" || point.0 > Step::Switch {
            assert_eq!((home.running(), home.place(), home.sessions()), (2, 40, 1), "{why}");
            assert!(!home.old_runs(), "{why}");
            assert_eq!(home.old_starts_alone(), (false, false), "{why}");
        } else {
            assert!(home.old_runs(), "{why}");
            assert_eq!(home.old_place(), 40, "{why}");
            taken(&home);
            assert_eq!((home.running(), home.place()), (2, 40), "again after {why}");
        }
    }
}

fn a_failing_takeover_stopped_anywhere_still_ends_with_the_old_server((how, recover): Recovery) {
    let to = build(2).upgrading().with(Fault::StopsOnTheRealData);
    let points = crash_points(&Home::with_an_old_server, &|home| attempt(home, &to));
    assert!(points.iter().any(|(at, _)| *at == Step::GoBack));
    for point in &points {
        let home = Home::with_an_old_server();
        home.crash_at(point);
        attempt(&home, &to);
        recover(&home);
        assert!(home.old_runs(), "{how} at {point:?}");
        assert_eq!(home.old_place(), 40, "{how} at {point:?}");
    }
}

fn changed_since() -> Home {
    let home = Home::with_an_old_server();
    taken(&home);
    home.read_on(900);
    home.db()
        .execute_batch(
            "DELETE FROM reader_session;
             UPDATE library_reader SET active=0 WHERE id='bo';",
        )
        .unwrap();
    home
}

#[test]
fn going_back_keeps_closed_what_was_closed_and_saves_what_was_written() {
    let home = changed_since();
    let plan = home.manager().give_back(true, &()).unwrap();
    assert_eq!(plan.outcome, Outcome::Planned);
    assert_eq!(home.running(), 2, "a preview changes nothing");
    let change = home.manager().give_back(false, &()).unwrap();
    assert_eq!(change.outcome, Outcome::GaveBack);
    only_the_old_one_runs(&home, "went back");
    let count = |asked: &str| -> i64 { home.old_db().query_row(asked, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        count("SELECT count(*) FROM reader_session"),
        0,
        "a removed device stays out"
    );
    assert_eq!(
        count("SELECT count(*) FROM library_reader WHERE active=1"),
        1,
        "a removed reader stays out"
    );
    let kept = change.kept.unwrap();
    assert!(fs::read_to_string(kept.file.unwrap()).unwrap().contains("900"));
    assert!(kept.add_back.unwrap().contains("import-writes"));
    assert_eq!(
        home.manager().give_back(false, &()).unwrap_err().code,
        Code::NothingTakenOver
    );
    home.takeover(&build(3).upgrading(), false).unwrap();
    assert_eq!((home.running(), home.sessions()), (3, 0));
}

fn going_back_stopped_anywhere_ends_with_one_whole_server((how, recover): Recovery, breaks: bool) {
    let back = |home: &Home| {
        let _ended = crashing(|| home.manager().give_back(false, &()).is_ok());
    };
    let prepare = || {
        let home = changed_since();
        if breaks {
            home.old_breaks();
        }
        home
    };
    let points = crash_points(&prepare, &back);
    assert!(points.len() > 8, "{points:?}");
    for point in &points {
        let why = format!("{how} at {point:?}, breaks {breaks}");
        let home = prepare();
        home.crash_at(point);
        back(&home);
        recover(&home);
        if breaks {
            assert_eq!((home.running(), home.place()), (2, 900), "{why}");
            assert_eq!(home.old_starts_alone(), (false, false), "{why}");
        } else {
            only_the_old_one_runs(&home, &why);
            assert_eq!(home.old_place(), 40, "{why}");
        }
    }
}

#[test]
fn the_backup_from_the_switch_outlives_updates_and_uninstalling_frees_the_old_server() {
    let home = Home::with_an_old_server();
    taken(&home);
    for number in 3..7 {
        let bundle = common::unsigned(&home.bundle(&build(number).upgrading()));
        home.manager().update(&bundle, &()).unwrap();
    }
    assert_eq!(home.running(), 6);
    home.manager().give_back(false, &()).unwrap();
    only_the_old_one_runs(&home, "went back after updates");
    home.takeover(&build(8).upgrading(), false).unwrap();
    home.manager()
        .uninstall(&wordperch_manager_api::Removal::default())
        .unwrap();
    home.power_returns();
    assert!(!home.old_runs(), "it isn't set to start by itself");
}

macro_rules! when {
    ($name:ident, $recovery:expr) => {
        mod $name {
            use super::*;

            #[test]
            fn a_takeover_stops_anywhere() {
                a_takeover_stopped_anywhere_ends_with_one_whole_server($recovery);
            }

            #[test]
            fn a_failing_takeover_stops_anywhere() {
                a_failing_takeover_stopped_anywhere_still_ends_with_the_old_server($recovery);
            }

            #[test]
            fn going_back_stops_anywhere() {
                going_back_stopped_anywhere_ends_with_one_whole_server($recovery, false);
            }

            #[test]
            fn going_back_to_a_broken_server_stops_anywhere() {
                going_back_stopped_anywhere_ends_with_one_whole_server($recovery, true);
            }
        }
    };
}

when!(killed, KILLED);
when!(without_power, WITHOUT_POWER);
