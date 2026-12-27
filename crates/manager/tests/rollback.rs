#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::path::Path;

use common::{Build, Fault, Home, build, unsigned};
use rusqlite::Connection;
use wordperch_manager_api::{Code, Manager as _, Outcome};
use wordperch_store::{Migration, Store, migrations, writes};

fn updated(to: &Build) -> Home {
    let home = Home::new();
    home.install(&build(1));
    home.manager().update(&unsigned(&home.bundle(to)), &()).unwrap();
    home
}

#[test]
fn going_back_without_a_database_change_keeps_everything_written() {
    let home = updated(&build(2));
    home.read_on(900);
    let change = home.manager().rollback(false, &()).unwrap();
    assert_eq!(change.outcome, Outcome::WentBack);
    assert!(change.kept.is_none());
    assert_eq!((home.running(), home.place(), home.sessions()), (1, 900, 1));
    assert_eq!(
        home.manager().rollback(false, &()).unwrap_err().code,
        Code::NothingToGoBackTo
    );
    home.manager().update(&unsigned(&home.bundle(&build(2))), &()).unwrap();
    assert_eq!(home.running(), 2);
}

#[test]
fn going_back_after_a_database_change_brings_what_readers_wrote_along() {
    let home = updated(&build(2).upgrading());
    home.read_on(900);
    home.db()
        .execute(
            "INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'0B0B', 'bo', 4102444800)",
            [],
        )
        .unwrap();
    fs::remove_file(home.root().join("data/plugins/clock.wasm")).unwrap();
    let change = home.manager().rollback(false, &()).unwrap();
    let kept = change.kept.unwrap();
    assert_eq!(kept.writes, Some(1), "{kept:?}");
    assert_eq!((home.running(), home.place()), (1, 900));
    assert_eq!(
        home.sessions(),
        2,
        "a device that signed in since the update stays signed in"
    );
    assert!(home.root().join("data/plugins/clock.wasm").exists());
    assert!(!home.root().join("work").exists());
    let whole = Connection::open(Path::new(&kept.folder).join("wordperch.sqlite3")).unwrap();
    let place: i64 = whole
        .query_row("SELECT utf16_offset FROM reading_checkpoint", [], |row| row.get(0))
        .unwrap();
    assert_eq!(place, 900, "the newer database is kept whole");

    assert_eq!((kept.brought, kept.add_back), (Some(1), None));
    assert_eq!(kept.left_out, Vec::<String>::new());
    let untouched = Connection::open(Path::new(&kept.folder).join("older.sqlite3")).unwrap();
    let place: i64 = untouched
        .query_row("SELECT utf16_offset FROM reading_checkpoint", [], |row| row.get(0))
        .unwrap();
    assert_eq!(place, 40, "the older database from before anything was added is kept");
    let store = Store::open(home.root().join("data/state/wordperch.sqlite3")).unwrap();
    let again = writes::import_writes(&store, Path::new(&kept.file.unwrap())).unwrap();
    assert_eq!((again.applied, home.place()), (vec![], 900));
}

#[test]
fn going_back_ends_well_when_nothing_could_be_added_and_says_so() {
    let home = updated(&build(2).upgrading().with(Fault::CannotAddWrites));
    home.read_on(900);
    let kept = home.manager().rollback(false, &()).unwrap().kept.unwrap();
    assert_eq!((home.running(), home.place()), (1, 40));
    assert_eq!((kept.brought, kept.writes), (None, Some(1)));
    assert!(
        kept.left_out[0].starts_with("What readers wrote since couldn't be added"),
        "{kept:?}"
    );
    let store = Store::open(home.root().join("data/state/wordperch.sqlite3")).unwrap();
    writes::import_writes(&store, Path::new(&kept.file.unwrap())).unwrap();
    assert_eq!(home.place(), 900);
}

#[test]
fn a_failed_update_goes_back_as_before() {
    let home = Home::new();
    home.install(&build(1));
    let to = build(2).upgrading().with(Fault::NeverReady);
    home.manager().update(&unsigned(&home.bundle(&to)), &()).unwrap_err();
    assert_eq!((home.running(), home.place()), (1, 40));
    let asked = home.commands();
    assert!(asked.contains(&"2: backup return-to".to_owned()), "{asked:?}");
    assert!(!asked.contains(&"2: backup go-back".to_owned()), "{asked:?}");
}

#[test]
fn a_newer_version_that_cannot_help_still_leaves_a_working_older_one() {
    let home = updated(&build(2).upgrading().with(Fault::CannotHelp));
    home.read_on(900);
    let change = home.manager().rollback(false, &()).unwrap();
    assert_eq!((home.running(), home.place()), (1, 40));
    assert_eq!(change.kept.unwrap().writes, Some(1));
    let asked = home.commands();
    assert!(asked.contains(&"2: backup return-to".to_owned()));
    assert!(asked.contains(&"1: backup return-to".to_owned()));
}

#[test]
fn an_older_version_that_no_longer_starts_brings_the_newer_one_back() {
    for to in [build(2), build(2).upgrading()] {
        let home = updated(&to);
        home.read_on(900);
        home.breaks(1);
        let problem = home.manager().rollback(false, &()).unwrap_err();
        assert_eq!(problem.code, Code::RollbackUndone, "{problem:?}");
        assert_eq!((home.running(), home.place()), (2, 900));
        assert_eq!(home.manager().status().unwrap().previous.unwrap().build, 1);
    }
}

#[test]
fn a_dry_run_says_whether_writes_would_be_set_aside() {
    let says = |home: &Home| {
        let plan = home.manager().rollback(true, &()).unwrap();
        assert_eq!(plan.outcome, Outcome::Planned);
        plan.plan.iter().any(|line| line.contains("Save what was written"))
            && plan.plan.iter().any(|line| line.contains("the Notebook, chats"))
    };
    assert!(!says(&updated(&build(2))));
    let home = updated(&build(2).upgrading());
    assert!(says(&home));
    assert_eq!(home.running(), 2);
}

#[test]
fn going_back_signs_out_the_tvs_that_may_not_use_all_ai() {
    let knows = |migration: &Migration| migration.version.as_str() == "146";
    let home = Home::new();
    home.install(&Build {
        newest: migrations().iter().position(knows).unwrap(),
        ..build(1)
    });
    let to = build(2).upgrading();
    home.manager().update(&unsigned(&home.bundle(&to)), &()).unwrap();
    let database = home.root().join("data/state/wordperch.sqlite3");
    let tvs = || -> Vec<String> {
        let db = Connection::open(&database).unwrap();
        let mut tvs = db.prepare("SELECT id FROM display_device ORDER BY id").unwrap();
        tvs.query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    Connection::open(&database)
        .unwrap()
        .execute_batch(
            "WITH tv(id,own_ai) AS (VALUES('no',0),('plans',2),('all',1))
             INSERT INTO display_device(id,principal_id,name,verifier,expires_at,own_ai)
             SELECT id,(SELECT principal_id FROM reading_checkpoint LIMIT 1),id,id,9999999999,own_ai FROM tv",
        )
        .unwrap();
    assert_eq!(tvs(), ["all", "no", "plans"]);
    let kept = home.manager().rollback(false, &()).unwrap().kept.unwrap();
    assert_eq!((kept.tvs_signed_out, tvs()), (2, vec!["all".to_owned()]));
}

#[test]
fn what_the_older_version_had_no_place_for_returns_with_the_next_update() {
    let home = Home::went_back_from_yearly_dates(&build(2).upgrading());
    let again = home.bundle(&build(2).upgrading());
    let change = home.manager().update(&unsigned(&again), &()).unwrap();
    assert_eq!((home.running(), home.yearly_dates()), (2, vec!["fair".to_owned()]));
    let said: Vec<_> = change.notes.iter().map(|note| note.message.as_str()).collect();
    assert_eq!(
        said,
        ["1 thing the version before had no place for is back: dates on the home page."]
    );
    assert_eq!(home.told().change.unwrap().returned, 1);

    home.db().execute("UPDATE home_date SET yearly=0", []).unwrap();
    let change = home
        .manager()
        .update(&unsigned(&home.bundle(&build(3).upgrading())), &())
        .unwrap();
    assert_eq!((change.notes, home.yearly_dates()), (Vec::new(), Vec::new()));
    assert_eq!(home.told().change.unwrap().returned, 0);
}

#[test]
fn an_update_works_even_if_what_was_left_out_cannot_return_yet() {
    let home = Home::went_back_from_yearly_dates(&build(2).upgrading());
    let to = build(2).upgrading().with(Fault::CannotReturnWrites);
    let change = home.manager().update(&unsigned(&home.bundle(&to)), &()).unwrap();
    assert_eq!((home.running(), home.yearly_dates()), (2, Vec::new()));
    assert!(
        change.notes[0].message.contains("isn't back yet: the disk is full."),
        "{change:?}"
    );
    home.manager()
        .update(&unsigned(&home.bundle(&build(3).upgrading())), &())
        .unwrap();
    assert_eq!((home.running(), home.yearly_dates()), (3, vec!["fair".to_owned()]));
}
