use std::path::Path;
use std::time::Duration;

use wordperch_core::java::{civil, zone};
use wordperch_jobs_api::Share;
use wordperch_jobs_api::backup::{Origin, Saved};
use wordperch_store::snapshot::MANIFEST_FILE;
use wordperch_store::{DATABASE_FILE, Error};

use super::*;
use crate::Tested;
use crate::api::Upkeep;
use crate::api::served::tests::api;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const MONDAY: i64 = 1_797_811_200;

type Jobs = <Tested as Services>::Jobs;

struct Home {
    api: Arc<Api<Tested>>,
    db: rusqlite::Connection,
    state: tempfile::TempDir,
}

fn at(day: i64, hour: i64, minute: i64) -> i64 {
    let midnight = MONDAY - i64::from(system_offset(MONDAY));
    midnight + day * DAY + hour * HOUR + minute * MINUTE
}

fn upkeep(nightly: Option<&str>) -> Upkeep {
    let read = |name: &str| match name {
        "WORDPERCH_NIGHTLY_BACKUPS" => nightly.map(str::to_owned),
        _ => Some("off".to_owned()),
    };
    Upkeep::read(&read, "1.0.0")
}

fn folder(directory: &Path, at: i64) {
    let (year, month, day) = civil(at.div_euclid(DAY));
    let time = at.rem_euclid(DAY);
    let (hour, minute, second) = (time / HOUR, time % HOUR / MINUTE, time % MINUTE);
    let name = format!("wordperch-{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}-nightly");
    let saved = directory.join(name);
    std::fs::create_dir_all(&saved).unwrap();
    std::fs::write(saved.join(DATABASE_FILE), b"x").unwrap();
    let manifest = r#"{"format":2,"schema":99,"sha256":"x","bytes":10,"capturedAt":"now","originals":[]}"#;
    std::fs::write(saved.join(MANIFEST_FILE), manifest).unwrap();
}

impl Home {
    fn new(nightly: Option<&str>) -> Self {
        let state = tempfile::tempdir().unwrap();
        wordperch_store::migrate(state.path(), &state.path().join("assets")).unwrap();
        let db = rusqlite::Connection::open(state.path().join(DATABASE_FILE)).unwrap();
        db.execute("UPDATE installation SET owner='owner'", []).unwrap();
        let mut server = api(state.path(), true, None);
        server.config.upkeep = upkeep(nightly);
        Self {
            api: Arc::new(server),
            db,
            state,
        }
    }

    fn with_backup(at: i64) -> Self {
        let home = Self::new(None);
        home.save(at);
        home
    }

    fn directory(&self) -> std::path::PathBuf {
        self.state.path().join("backups")
    }

    fn save(&self, at: i64) {
        folder(&self.directory(), at);
    }

    async fn look_after(&self, now: i64, up: i64) -> bool {
        look(&self.api, clock(now, system_offset(now), up)).await.unwrap()
    }

    async fn look(&self, now: i64) -> bool {
        self.look_after(now, DAY).await
    }

    async fn end(&self, state: &'static str, at: i64) {
        let share = Share {
            kind: backup::KIND,
            prefix: "",
        };
        self.api
            .db(move |store| {
                store.write(|tx| {
                    let run = Jobs::claim(tx, share, "token", at)?.unwrap();
                    Jobs::finish(tx, &run, state, None, at)?;
                    Ok::<_, Error>(())
                })
            })
            .await
            .unwrap();
        if state == "done" {
            self.save(at);
        }
    }

    fn queued(&self) -> Vec<(String, String)> {
        let mut jobs = self
            .db
            .prepare("SELECT subject,state FROM server_job ORDER BY created_at")
            .unwrap();
        let rows = jobs.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
        rows.map(Result::unwrap).collect()
    }
}

#[tokio::test]
async fn a_backup_starts_at_two_at_night_and_not_before() {
    let home = Home::with_backup(at(0, 2, 0));
    for (hour, minute) in [(3, 0), (12, 0), (23, 59)] {
        assert!(!home.look(at(0, hour, minute)).await, "{hour}:{minute} the same day");
    }
    assert!(!home.look(at(1, 1, 59)).await);
    assert_eq!(home.queued(), []);
    assert!(home.look(at(1, 2, 0)).await);
    assert_eq!(home.queued(), [("nightly".to_owned(), "queued".to_owned())]);
}

#[tokio::test]
async fn one_night_gets_one_backup() {
    let home = Home::with_backup(at(0, 2, 0));
    assert!(home.look(at(1, 2, 0)).await);
    assert!(!home.look(at(1, 2, 1)).await, "it is already waiting");
    home.end("done", at(1, 2, 3)).await;
    for minute in (4..4 * 60).step_by(7) {
        assert!(!home.look(at(1, 2, minute)).await, "it already ran");
    }
    assert!(home.look(at(2, 2, 0)).await, "the next night has its own");
}

#[tokio::test]
async fn a_backup_that_failed_is_not_tried_all_night() {
    let home = Home::with_backup(at(0, 2, 0));
    assert!(home.look(at(1, 2, 0)).await);
    home.end("failed", at(1, 2, 1)).await;
    for hour in 2..=5 {
        assert!(!home.look(at(1, hour, 30)).await);
    }
    assert!(home.look(at(1, 14, 1)).await, "it is tried once more that day");
}

#[tokio::test]
async fn a_server_that_was_off_at_night_catches_up() {
    let home = Home::with_backup(at(0, 2, 0));
    assert!(!home.look_after(at(1, 9, 0), 0).await, "the last one is recent enough");
    assert!(home.look_after(at(1, 14, 1), MINUTE).await);

    let away = Home::with_backup(at(0, 2, 0));
    assert!(away.look_after(at(9, 12, 0), 0).await, "nine days off");

    let first = Home::new(None);
    assert!(!first.look_after(at(0, 12, 0), HOUR - 1).await, "just set up");
    assert!(first.look_after(at(0, 13, 0), HOUR).await);
}

#[tokio::test]
async fn a_server_nobody_owns_yet_has_nothing_to_back_up() {
    let home = Home::new(None);
    home.db.execute("UPDATE installation SET owner=NULL", []).unwrap();
    assert!(!home.look(at(1, 3, 0)).await);
}

#[tokio::test]
async fn a_clock_that_was_wrong_does_not_stop_the_backups() {
    let home = Home::with_backup(at(0, 2, 0));
    assert!(home.look(at(900, 2, 0)).await);
    home.end("done", at(900, 2, 1)).await;
    assert!(home.look(at(1, 2, 0)).await, "the clock was put right the next day");
    home.end("done", at(1, 2, 1)).await;
    assert!(!home.look(at(1, 2, 2)).await);
    assert!(home.look(at(2, 2, 0)).await);
}

fn nights(place: &str, from: i64, days: i64) -> Vec<(i64, i64)> {
    let place = zone(Some(place));
    let mut saved = vec![Saved {
        name: String::new(),
        origin: Origin::Nightly,
        at: from - 12 * HOUR,
        bytes: 1,
    }];
    let mut taken = Vec::new();
    for now in (from..from + days * DAY).step_by(60) {
        let offset = place.offset_at(now);
        if Jobs::due(&saved, clock(now, offset, DAY)) {
            saved[0].at = now;
            let local = now + i64::from(offset);
            taken.push((local.div_euclid(DAY), local.rem_euclid(DAY) / HOUR));
        }
    }
    taken
}

#[test]
fn every_night_has_one_backup_when_the_clocks_change() {
    for (place, sunday) in [
        ("America/New_York", 1_772_928_000),
        ("America/New_York", 1_793_491_200),
        ("Europe/London", 1_774_742_400),
        ("Europe/London", 1_792_886_400),
    ] {
        let taken = nights(place, sunday - 2 * DAY + 12 * HOUR, 4);
        let days: Vec<i64> = taken.iter().map(|(day, _)| *day - sunday / DAY).collect();
        assert_eq!(days, [-1, 0, 1, 2], "{place}: {taken:?}");
        assert!(
            taken.iter().all(|(_, hour)| (2..=5).contains(hour)),
            "{place}: {taken:?}"
        );
    }
}

#[tokio::test]
async fn turning_it_off_in_the_environment_stops_it() {
    for (value, expected) in [(Some("off"), 0), (Some("OFF "), 0), (Some("on"), 1), (None, 1)] {
        let home = Home::new(value);
        home.save(now() - 3 * DAY);
        queue(&home.api).await;
        assert_eq!(home.queued().len(), expected, "{value:?}");
        queue(&home.api).await;
        assert_eq!(home.queued().len(), expected, "it looks once a minute");
    }
}

#[tokio::test]
async fn a_running_server_makes_an_overdue_backup_by_itself() {
    let home = Home::new(None);
    home.save(now() - 3 * DAY);
    let before = now();
    crate::api::jobs::spawn(&home.api);
    let made = async {
        while home.queued().first().is_none_or(|(_, state)| state != "done") {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let made = tokio::time::timeout(Duration::from_secs(20), made).await;
    assert!(made.is_ok(), "{:?}", home.queued());
    let saved = Jobs::list_saved(&home.directory());
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].origin, Origin::Nightly);
    assert!(saved[0].at >= before);
    assert_eq!(home.queued(), [("nightly".to_owned(), "done".to_owned())]);
}
