#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_jobs::Jobs;
use wordperch_jobs_api::alerts::{AlertKind, Alerts, Finding, KnownRelease, Round};
use wordperch_store::migrations;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

fn finding(kind: AlertKind, subject: &str, since: i64) -> Finding {
    Finding {
        kind,
        subject: subject.to_owned(),
        name: format!("{subject} library"),
        since,
    }
}

fn round(found: &[Finding]) -> Round {
    Round {
        found: found.to_vec(),
        unsure: Vec::new(),
    }
}

#[test]
fn an_alert_starts_once_and_goes_when_the_problem_ends() {
    let db = fresh();
    let quiet = finding(AlertKind::LibrarySilent, "kavita", 100);
    assert_eq!(
        Jobs::settle(&db, &round(std::slice::from_ref(&quiet))).unwrap(),
        std::slice::from_ref(&quiet)
    );
    let later = finding(AlertKind::LibrarySilent, "kavita", 900);
    assert_eq!(Jobs::settle(&db, &round(std::slice::from_ref(&later))).unwrap(), []);
    assert_eq!(
        Jobs::standing(&db, 1_000).unwrap(),
        std::slice::from_ref(&quiet),
        "it keeps when it began"
    );
    assert_eq!(Jobs::settle(&db, &Round::default()).unwrap(), []);
    assert_eq!(Jobs::standing(&db, 1_000).unwrap(), []);
    assert_eq!(
        Jobs::settle(&db, &round(std::slice::from_ref(&later))).unwrap(),
        [later]
    );
}

#[test]
fn an_answer_that_is_not_certain_changes_nothing() {
    let db = fresh();
    let unsure = Round {
        found: Vec::new(),
        unsure: vec![(AlertKind::LibrarySilent, "kavita".to_owned())],
    };
    assert_eq!(Jobs::settle(&db, &unsure).unwrap(), []);
    assert_eq!(Jobs::standing(&db, 1_000).unwrap(), []);
    let quiet = finding(AlertKind::LibrarySilent, "kavita", 100);
    let other = finding(AlertKind::LibrarySilent, "attic", 100);
    Jobs::settle(&db, &round(&[quiet.clone(), other])).unwrap();
    Jobs::settle(&db, &unsure).unwrap();
    assert_eq!(Jobs::standing(&db, 1_000).unwrap(), [quiet]);
}

#[test]
fn not_now_hides_one_alert_for_a_while() {
    let db = fresh();
    let disk = finding(AlertKind::DiskFull, "", 100);
    let update = finding(AlertKind::ServerUpdate, "1.2.0", 200);
    Jobs::settle(&db, &round(&[update.clone(), disk.clone()])).unwrap();
    assert_eq!(Jobs::standing(&db, 300).unwrap(), [disk.clone(), update.clone()]);
    assert!(Jobs::snooze(&db, AlertKind::ServerUpdate, "1.2.0", 500).unwrap());
    assert!(!Jobs::snooze(&db, AlertKind::ServerUpdate, "9.9.9", 500).unwrap());
    assert_eq!(Jobs::standing(&db, 300).unwrap(), std::slice::from_ref(&disk));
    assert_eq!(Jobs::set_aside(&db, 300).unwrap(), std::slice::from_ref(&update));
    assert_eq!(Jobs::settle(&db, &round(&[update.clone(), disk.clone()])).unwrap(), []);
    assert_eq!(Jobs::standing(&db, 500).unwrap(), [disk, update]);
    assert_eq!(Jobs::set_aside(&db, 500).unwrap(), []);
    let newer = finding(AlertKind::ServerUpdate, "1.3.0", 400);
    assert_eq!(
        Jobs::settle(&db, &round(std::slice::from_ref(&newer))).unwrap(),
        std::slice::from_ref(&newer)
    );
    assert_eq!(Jobs::standing(&db, 450).unwrap(), [newer], "a newer version asks again");
}

#[test]
fn the_last_backup_to_end_says_whether_backups_fail() {
    let db = fresh();
    assert_eq!(Jobs::failed_backup(&db).unwrap(), None);
    let ended = |id: &str, kind: &str, state: &str, at: i64| {
        db.execute(
            "INSERT INTO server_job(id, kind, subject, title, state, position, created_at, finished_at)
             VALUES(?1, ?2, ?1, ?1, ?3, 1, 0, ?4)",
            rusqlite::params![id, kind, state, at],
        )
        .unwrap();
    };
    ended("a", "backup", "failed", 100);
    ended("other", "pdf_pages", "done", 900);
    ended("stopped", "backup", "cancelled", 950);
    assert_eq!(Jobs::failed_backup(&db).unwrap(), Some(100));
    ended("b", "backup", "done", 200);
    assert_eq!(Jobs::failed_backup(&db).unwrap(), None);
}

#[test]
fn the_last_answer_about_releases_is_kept() {
    let db = fresh();
    assert_eq!(Jobs::release(&db).unwrap(), None);
    for version in [None, Some("1.2.0".to_owned())] {
        let known = KnownRelease {
            notes: version.as_ref().map(|v| format!("https://example.test/{v}")),
            version,
            checked_at: 5,
        };
        Jobs::keep_release(&db, &known).unwrap();
        assert_eq!(Jobs::release(&db).unwrap(), Some(known));
    }
}

#[test]
fn every_kind_has_its_own_name() {
    for kind in AlertKind::ALL {
        assert_eq!(AlertKind::parse(kind.name()), Some(kind));
    }
    assert_eq!(AlertKind::parse("unknown"), None);
}
