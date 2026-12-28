#![expect(clippy::unwrap_used, reason = "a folder that cannot be made fails the test")]

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_jobs::backup::{
    self, Clock, Ended, Origin, Plan, Saved, destination, due, list, missed_nights, next_due, own_second, remove,
    surplus,
};
use wordperch_jobs_api::backup::restore_advice;
use wordperch_store::snapshot::{self, MANIFEST_FILE};
use wordperch_store::{DATABASE_FILE, Store, migrate};

const HOUR: i64 = 3_600;
const DAY: i64 = 24 * HOUR;
const NOW: i64 = 1_797_538_503;
const MIDNIGHT: i64 = 1_797_811_200;

fn saved(origin: Origin, at: i64) -> Saved {
    let path = destination(Path::new("/nowhere"), at, origin);
    Saved {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        origin,
        at,
        bytes: 1,
    }
}

fn folder(directory: &Path, origin: Origin, at: i64) -> String {
    let path = destination(directory, at, origin);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join(DATABASE_FILE), b"x").unwrap();
    fs::write(
        path.join(MANIFEST_FILE),
        r#"{"format":2,"schema":99,"sha256":"x","bytes":10,"capturedAt":"now","originals":[{"sha256":"y","bytes":5}]}"#,
    )
    .unwrap();
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn clock(hour: i64, up: i64) -> Clock {
    Clock { now: NOW, hour, up }
}

#[test]
fn a_backup_made_in_the_same_second_as_another_is_still_the_newest() {
    let dir = tempfile::tempdir().unwrap();
    folder(dir.path(), Origin::Nightly, NOW);
    for origin in [Origin::Manual, Origin::Nightly, Origin::Manual] {
        let made = folder(dir.path(), origin, own_second(&list(dir.path()), NOW));
        assert_eq!(list(dir.path())[0].name, made);
    }
    assert_eq!(own_second(&list(dir.path()), NOW - 1), NOW - 1);
}

#[test]
fn backups_are_listed_newest_first_with_where_they_came_from() {
    let dir = tempfile::tempdir().unwrap();
    let manual = folder(dir.path(), Origin::Manual, NOW);
    let again = folder(dir.path(), Origin::Manual, NOW);
    let nightly = folder(dir.path(), Origin::Nightly, NOW - DAY);
    let before = folder(dir.path(), Origin::BeforeRestore, NOW + DAY);
    assert_eq!(manual, "wordperch-20261217-201503");
    assert_eq!(again, "wordperch-20261217-201503-2");
    assert_eq!(nightly, "wordperch-20261216-201503-nightly");
    assert_eq!(before, "wordperch-20261218-201503-before-restore");
    let found = list(dir.path());
    let names: Vec<&str> = found.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [&*before, &*again, &*manual, &*nightly]);
    assert_eq!(
        (found[2].origin, found[2].at, found[2].bytes),
        (Origin::Manual, NOW, 15)
    );
    assert_eq!(found[3].origin, Origin::Nightly);
}

#[test]
fn nothing_unrecognised_is_listed_or_removed() {
    let dir = tempfile::tempdir().unwrap();
    let real = folder(dir.path(), Origin::Manual, NOW);
    let others = [
        "wordperch-20261217-201503-kept",
        "wordperch-20261217-201503-1",
        "wordperch-20261317-201503",
        "wordperch-20260230-201503",
        "wordperch-20261217-251503",
        "wordperch-20261217",
        "before-120-20261217",
        "wordperch-é0261217-201503",
    ];
    for name in others {
        fs::create_dir_all(dir.path().join(name)).unwrap();
        for file in [DATABASE_FILE, MANIFEST_FILE] {
            fs::copy(dir.path().join(&real).join(file), dir.path().join(name).join(file)).unwrap();
        }
    }
    fs::create_dir(dir.path().join("wordperch-20261216-201503")).unwrap();
    std::os::unix::fs::symlink(dir.path().join(&real), dir.path().join("wordperch-20261215-201503")).unwrap();
    assert_eq!(list(dir.path()).len(), 1);
    for name in others.iter().copied().chain(["..", "", "wordperch-20261215-201503"]) {
        assert!(!remove(dir.path(), name).unwrap(), "{name}");
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), others.len() + 3);
    assert!(remove(dir.path(), &real).unwrap());
    assert!(!dir.path().join(&real).exists());
    assert_eq!(list(Path::new("/nowhere")), []);
}

#[test]
fn a_season_of_nights_leaves_a_week_and_four_weeks_before_it() {
    let mut kept: Vec<Saved> = Vec::new();
    for night in 0..90 {
        kept.insert(0, saved(Origin::Nightly, NOW + night * DAY));
        let gone: BTreeSet<String> = surplus(&kept).into_iter().collect();
        kept.retain(|backup| !gone.contains(&backup.name));
    }
    let last = NOW + 89 * DAY;
    let ages: Vec<i64> = kept.iter().map(|backup| (last - backup.at) / DAY).collect();
    assert_eq!(ages.len(), 11, "{ages:?}");
    assert_eq!(ages[..7], [0, 1, 2, 3, 4, 5, 6]);
    assert!(ages[7..].windows(2).all(|pair| pair[1] - pair[0] <= 7), "{ages:?}");
    assert!((21..=28).contains(ages.last().unwrap()), "{ages:?}");
}

#[test]
fn backups_a_person_made_are_never_tidied() {
    let mut all: Vec<Saved> = (0..40).map(|n| saved(Origin::Manual, NOW - n * DAY)).collect();
    all.extend((0..5).map(|n| saved(Origin::BeforeRestore, NOW - n * DAY)));
    assert_eq!(
        surplus(&all),
        [
            "wordperch-20261214-201503-before-restore",
            "wordperch-20261213-201503-before-restore"
        ]
    );
}

#[test]
fn a_nightly_backup_waits_for_the_night_unless_it_is_overdue() {
    let aged = |hours: i64| vec![saved(Origin::Nightly, NOW - hours * HOUR)];
    for (hours, hour, expected) in [
        (21, 2, true),
        (21, 5, true),
        (21, 1, false),
        (21, 6, false),
        (19, 3, false),
        (35, 12, false),
        (37, 12, true),
    ] {
        assert_eq!(
            due(&aged(hours), clock(hour, 0)),
            expected,
            "{hours} hours old at {hour}"
        );
    }
}

#[test]
fn the_first_backup_comes_at_night_or_after_an_hour() {
    assert!(due(&[], clock(3, 0)));
    assert!(!due(&[], clock(12, HOUR - 1)));
    assert!(due(&[], clock(12, HOUR)));
}

#[test]
fn a_manual_backup_counts_and_one_before_a_restore_or_from_the_future_does_not() {
    assert!(!due(&[saved(Origin::Manual, NOW - HOUR)], clock(3, DAY)));
    let old = saved(Origin::Nightly, NOW - 3 * DAY);
    assert!(due(
        &[saved(Origin::BeforeRestore, NOW - HOUR), old.clone()],
        clock(12, 0)
    ));
    assert!(due(&[saved(Origin::Manual, NOW + 9 * DAY), old], clock(12, 0)));
}

fn install(root: &Path) -> Store {
    let (state, assets) = (root.join("state"), root.join("assets"));
    migrate(&state, &assets).unwrap();
    let original = root.join("original");
    fs::write(&original, b"Synthetic original").unwrap();
    let digest = snapshot::file_digest(&original).unwrap();
    fs::create_dir_all(assets.join("originals")).unwrap();
    fs::rename(original, assets.join(format!("originals/{digest}.epub"))).unwrap();
    Connection::open(state.join(DATABASE_FILE))
        .unwrap()
        .execute_batch(&format!(
            "INSERT INTO library_series(id) VALUES('series');
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
               VALUES('e','series','{digest}','wp-epub-text-1');"
        ))
        .unwrap();
    Store::open(state.join(DATABASE_FILE)).unwrap()
}

#[test]
fn nightly_copies_share_a_book_and_tidy_up_after_themselves() {
    let dir = tempfile::tempdir().unwrap();
    let store = install(dir.path());
    let (directory, assets) = (dir.path().join("backups"), dir.path().join("assets"));
    let plan = |origin| Plan {
        directory: &directory,
        assets: &assets,
        origin,
        keep: None,
    };
    for n in 1..=5 {
        folder(&directory, Origin::BeforeRestore, NOW - n * DAY);
    }
    backup::run(&store, plan(Origin::Manual), &mut |_, _| true).unwrap();
    backup::run(&store, plan(Origin::Nightly), &mut |_, _| true).unwrap();
    let found = list(&directory);
    let count = |origin| found.iter().filter(|b| b.origin == origin).count();
    assert_eq!(count(Origin::BeforeRestore), 3);
    let books: Vec<u64> = found
        .iter()
        .filter(|b| b.origin != Origin::BeforeRestore)
        .map(|b| {
            let mut books = fs::read_dir(directory.join(&b.name).join("originals")).unwrap();
            books.next().unwrap().unwrap().metadata().unwrap().ino()
        })
        .collect();
    assert_eq!(books.len(), 2);
    assert_eq!(books[0], books[1], "the second copy takes no more space");
}

#[test]
fn a_full_disk_is_refused_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let store = install(dir.path());
    let (directory, assets) = (dir.path().join("backups"), dir.path().join("assets"));
    let plan = Plan {
        directory: &directory,
        assets: &assets,
        origin: Origin::Nightly,
        keep: None,
    };
    let full = backup::run_with(&store, plan, &|_| Ok(backup::SPACE_MARGIN), &mut |_, _| true);
    assert_eq!(full, Err(Ended::Failed("backup_no_space")));
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
    let unknown = |_: &Path| Err(std::io::Error::other("not told"));
    assert!(backup::run_with(&store, plan, &unknown, &mut |_, _| true).is_ok());
}

#[test]
fn every_way_a_restore_can_end_badly_says_what_to_do() {
    let unknown = restore_advice("something_new", Language::English);
    for reason in [
        "backup_newer",
        "backup_damaged",
        "backup_not_upgraded",
        "restore_no_space",
        "restore_backup_failed",
        "restore_write_failed",
        "restore_not_started",
        "restore_interrupted",
    ] {
        assert_ne!(restore_advice(reason, Language::English), unknown, "{reason}");
    }
}

#[test]
fn the_backup_being_restored_is_not_tidied_away() {
    let dir = tempfile::tempdir().unwrap();
    let store = install(dir.path());
    let (directory, assets) = (dir.path().join("backups"), dir.path().join("assets"));
    let old: Vec<String> = (1..=4)
        .map(|n| folder(&directory, Origin::BeforeRestore, NOW - n * DAY))
        .collect();
    let plan = Plan {
        directory: &directory,
        assets: &assets,
        origin: Origin::BeforeRestore,
        keep: Some(&old[3]),
    };
    backup::run(&store, plan, &mut |_, _| true).unwrap();
    let names: Vec<String> = list(&directory).into_iter().map(|b| b.name).collect();
    assert_eq!(names[1..], [old[0].clone(), old[1].clone(), old[3].clone()]);
}

fn night(day: i64, hour: i64) -> i64 {
    MIDNIGHT + day * DAY + hour * HOUR
}

fn waits(saved: &[Saved], now: i64, up: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
    let hour = (now + offset(now)).rem_euclid(DAY) / HOUR;
    next_due(saved, Clock { now, hour, up }, offset)
}

#[test]
fn the_next_backup_is_the_moment_the_server_would_start_it() {
    let utc = |_| 0;
    let last = [saved(Origin::Nightly, night(0, 2))];
    assert_eq!(waits(&last, night(0, 12), DAY, &utc), night(1, 2));
    assert_eq!(
        waits(&last, night(2, 12), DAY, &utc),
        night(2, 12),
        "an overdue one starts now"
    );
    let evening = [saved(Origin::Manual, night(0, 23))];
    assert_eq!(
        waits(&evening, night(1, 1), DAY, &utc),
        night(2, 2),
        "the night after a backup made by hand is skipped"
    );
    assert_eq!(
        waits(&[], night(0, 12), 0, &utc),
        night(0, 13),
        "the first after an hour"
    );
    let madrid = |_| 2 * HOUR;
    let there = [saved(Origin::Nightly, night(1, 0))];
    assert_eq!(waits(&there, night(1, 12), DAY, &madrid), night(2, 0));
}

#[test]
fn a_night_is_missed_once_it_ended_without_a_backup() {
    let utc = |_| 0;
    assert_eq!(missed_nights(night(0, 2), night(1, 5), &utc), 0, "the night isn't over");
    assert_eq!(missed_nights(night(0, 2), night(1, 6), &utc), 1);
    assert_eq!(missed_nights(night(0, 2), night(4, 12), &utc), 4);
    assert_eq!(
        missed_nights(night(0, 14), night(1, 12), &utc),
        0,
        "one made in the afternoon is recent enough"
    );
    let auckland = |_| 13 * HOUR;
    assert_eq!(missed_nights(night(0, 13), night(1, 16), &auckland), 0);
    assert_eq!(missed_nights(night(0, 13), night(1, 17), &auckland), 1);
    assert_eq!(missed_nights(0, night(0, 12), &utc), 365, "it counts no further back");
}
