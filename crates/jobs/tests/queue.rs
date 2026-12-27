#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::fs;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_jobs::kinds::{self, Registered};
use wordperch_jobs::{Action, Controlled, Share, backup, control, for_reader, list};
use wordperch_store::{DATABASE_FILE, Store, StoreError, Transaction, migrations};

const ALL: Registered = Registered {
    library: true,
    catalog_syncs: true,
};
const NO_LIBRARY: Registered = Registered {
    library: false,
    catalog_syncs: true,
};

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);
         INSERT INTO flyway_schema_history VALUES(1, '72', 1);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

fn w<T>(store: &Store, f: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>) -> T {
    store.write(|tx| f(tx).map_err(StoreError::from)).unwrap()
}

fn r<T>(store: &Store, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> T {
    store.read(|db| f(db).map_err(StoreError::from)).unwrap()
}

fn submit(store: &Store, id: &str, kind: &str, subject: &str, principal: Option<&str>, now: i64) {
    w(store, |tx| {
        let job = wordperch_jobs::Submission {
            id,
            kind,
            subject,
            title: id,
            principal,
        };
        wordperch_jobs::submit(tx, job, now)
    });
}

fn act(store: &Store, id: &str, action: Action, registered: Registered) -> Controlled {
    w(store, |tx| control(tx, id, action, registered, 1_000))
}

fn ids(store: &Store) -> Vec<String> {
    r(store, |db| list(db, ALL, Language::English, 1_000))
        .into_iter()
        .map(|j| j.id)
        .collect()
}

fn job(store: &Store, id: &str, registered: Registered, now: i64) -> wordperch_jobs::ServerJob {
    r(store, |db| list(db, registered, Language::English, now))
        .into_iter()
        .find(|j| j.id == id)
        .unwrap()
}

fn claim(store: &Store, kind: &str, token: &str, now: i64) -> wordperch_jobs::Run {
    w(store, |tx| {
        wordperch_jobs::claim(tx, Share { kind, prefix: "" }, token, now)
    })
    .unwrap()
}

#[test]
fn the_owner_reorders_waiting_jobs() {
    let (_dir, store) = store();
    for (n, id) in (100..).zip(["first", "b", "c", "d"]) {
        submit(&store, id, "steps", id, None, n);
    }
    claim(&store, "steps", "t", 200);
    assert_eq!(job(&store, "b", ALL, 1_000).actions, ["pause", "cancel", "down"]);
    assert_eq!(job(&store, "d", ALL, 1_000).actions, ["pause", "cancel", "up"]);
    assert_eq!(act(&store, "d", Action::Up, ALL), Controlled::Done { stop: false });
    assert_eq!(act(&store, "d", Action::Up, ALL), Controlled::Done { stop: false });
    assert_eq!(act(&store, "d", Action::Up, ALL), Controlled::Unavailable);
    assert_eq!(act(&store, "b", Action::Down, ALL), Controlled::Done { stop: false });
    assert_eq!(ids(&store), ["first", "d", "c", "b"]);
    assert_eq!(act(&store, "first", Action::Up, ALL), Controlled::Unavailable);
    assert_eq!(act(&store, "missing", Action::Pause, ALL), Controlled::Unavailable);
}

#[test]
fn pausing_and_cancelling_a_run_stops_it_at_its_next_report() {
    let (_dir, store) = store();
    submit(&store, "a", "pdf_pages", "a", None, 100);
    let run = claim(&store, "pdf_pages", "token", 200);
    assert_eq!(job(&store, "a", ALL, 1_000).actions, ["pause", "cancel"]);
    assert_eq!(job(&store, "a", NO_LIBRARY, 1_000).actions, ["cancel"]);
    assert_eq!(act(&store, "a", Action::Pause, NO_LIBRARY), Controlled::Unavailable);
    assert_eq!(act(&store, "a", Action::Pause, ALL), Controlled::Done { stop: true });
    let reported = w(&store, |tx| wordperch_jobs::report(tx, &run, 1, Some(3), None));
    assert!(!reported, "a paused run stops at its next report");
    assert_eq!(job(&store, "a", ALL, 1_000).actions, ["resume", "cancel"]);
    assert_eq!(act(&store, "a", Action::Pause, ALL), Controlled::Unavailable);
    assert_eq!(act(&store, "a", Action::Resume, ALL), Controlled::Done { stop: false });
    let again = claim(&store, "pdf_pages", "token-2", 300);
    assert_eq!(act(&store, "a", Action::Cancel, ALL), Controlled::Done { stop: true });
    let cancelled = job(&store, "a", ALL, 1_000);
    assert_eq!(
        (cancelled.state.as_str(), cancelled.finished_at),
        ("cancelled", Some(1_000))
    );
    assert!(!w(&store, |tx| wordperch_jobs::report(tx, &again, 2, None, None)));
    assert_eq!(act(&store, "a", Action::Resume, ALL), Controlled::Unavailable);
}

#[test]
fn a_backup_cant_pause_while_it_runs_but_waits_held_back() {
    let (_dir, store) = store();
    submit(&store, "running", "backup", "server", None, 100);
    claim(&store, "backup", "t", 200);
    submit(&store, "waiting", "steps", "b", None, 101);
    assert_eq!(job(&store, "running", ALL, 1_000).actions, ["cancel"]);
    assert_eq!(act(&store, "running", Action::Pause, ALL), Controlled::Unavailable);
    assert_eq!(
        act(&store, "waiting", Action::Pause, ALL),
        Controlled::Done { stop: false }
    );
    assert_eq!(job(&store, "waiting", ALL, 1_000).state, "paused");
}

#[test]
fn a_failure_says_what_to_do_and_a_resume_starts_its_attempts_again() {
    let (_dir, store) = store();
    for (kind, reason, advice) in [
        ("backup", "backup_write_failed", "The server couldn't write"),
        ("catalog_sync", "upstream_key_rejected", "Kavita refused"),
        ("pdf_pages", "original_missing", "The book's file"),
        (
            "other",
            "interrupted_repeatedly",
            "The server stopped during this job 5 times.",
        ),
        ("backup", "unexpected_error", "Something unexpected"),
    ] {
        let id = format!("{kind}-{reason}");
        submit(&store, &id, kind, &id, None, 100);
        let run = claim(&store, kind, "t", 200);
        w(&store, |tx| {
            wordperch_jobs::finish(tx, &run, "failed", Some(reason), 300)
        });
        let failed = job(&store, &id, ALL, 1_000);
        assert!(failed.advice.as_deref().unwrap().starts_with(advice), "{failed:?}");
        assert_eq!(failed.actions, ["resume", "cancel"]);
    }
    let shared = job(&store, "catalog_sync-upstream_key_rejected", NO_LIBRARY, 1_000);
    assert_eq!(
        shared.advice.as_deref(),
        Some(kinds::advice("upstream_key_rejected", Language::English))
    );
    assert_eq!(
        act(&store, "backup-backup_write_failed", Action::Resume, ALL),
        Controlled::Done { stop: false }
    );
    let attempts: i64 = r(&store, |db| {
        db.query_row(
            "SELECT attempts FROM server_job WHERE id='backup-backup_write_failed'",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(attempts, 0);
    submit(&store, "failed-sync", "catalog_sync", "c1/ann", None, 400);
    let run = claim(&store, "catalog_sync", "t", 401);
    w(&store, |tx| {
        wordperch_jobs::finish(tx, &run, "failed", Some("library_unreachable"), 402)
    });
    submit(&store, "newer-sync", "catalog_sync", "c1/ann", None, 403);
    assert_eq!(act(&store, "failed-sync", Action::Resume, ALL), Controlled::Unavailable);
    assert_eq!(job(&store, "failed-sync", ALL, 1_000).state, "failed");
}

#[test]
fn a_reader_sees_their_own_jobs_and_the_servers_without_names_or_controls() {
    let (_dir, store) = store();
    submit(&store, "mine", "steps", "mine", Some("ann"), 100);
    submit(&store, "theirs", "steps", "theirs", Some("bob"), 100);
    submit(&store, "server", "steps", "server", None, 100);
    let seen = r(&store, |db| for_reader(db, "ann", ALL, Language::English, 1_000));
    assert_eq!(
        seen.iter().map(|j| j.id.as_str()).collect::<Vec<_>>(),
        ["mine", "server"]
    );
    assert!(seen.iter().all(|j| j.actions.is_empty() && j.reader.is_none()));
    let owner = r(&store, |db| list(db, ALL, Language::English, 1_000));
    assert_eq!(owner.len(), 3);
    assert_eq!(owner[0].reader.as_deref(), Some("Ann"));
    let text = serde_json::to_string(&owner[2]).unwrap();
    assert_eq!(
        text,
        r#"{"id":"server","kind":"steps","title":"server","reader":null,"state":"queued","done":0,"total":null,"etaSeconds":null,"failure":null,"advice":null,"actions":["pause","cancel","up"],"createdAt":100,"startedAt":null,"finishedAt":null}"#
    );
}

#[test]
fn an_estimate_comes_from_the_current_runs_pace() {
    let (_dir, store) = store();
    submit(&store, "a", "steps", "a", None, 100);
    let run = claim(&store, "steps", "t", 1_000);
    assert_eq!(job(&store, "a", ALL, 1_000).eta_seconds, None);
    w(&store, |tx| wordperch_jobs::report(tx, &run, 2, Some(10), None));
    assert_eq!(job(&store, "a", ALL, 1_001).eta_seconds, None, "under two seconds");
    assert_eq!(job(&store, "a", ALL, 1_020).eta_seconds, Some(80));
}

#[test]
fn finished_jobs_are_kept_a_week_and_failures_a_month() {
    let (_dir, store) = store();
    let day = 86_400;
    let now = 100 * day;
    for (id, state, ended) in [
        ("done-old", "done", now - 8 * day),
        ("done-new", "done", now - 6 * day),
        ("cancelled-old", "cancelled", now - 8 * day),
        ("failed-week", "failed", now - 8 * day),
        ("failed-old", "failed", now - 31 * day),
    ] {
        w(&store, |tx| {
            tx.execute(
                "INSERT INTO server_job(id, kind, subject, title, state, position, created_at, finished_at)
                     VALUES(?1, 'steps', ?1, ?1, ?2, 1, 0, ?3)",
                rusqlite::params![id, state, ended],
            )
        });
    }
    assert_eq!(w(&store, |tx| wordperch_jobs::prune(tx, now)), 3);
    let left: Vec<String> = r(&store, |db| list(db, ALL, Language::English, now))
        .into_iter()
        .map(|j| j.id)
        .collect();
    assert_eq!(left, ["failed-week", "done-new"]);
}

#[test]
fn jobs_that_end_in_the_same_second_keep_one_order() {
    let ended = |ids: [(&str, i64); 4]| {
        let (_dir, store) = store();
        for (id, created) in ids {
            w(&store, |tx| {
                tx.execute(
                    "INSERT INTO server_job(id, kind, subject, title, state, position, created_at, finished_at)
                         VALUES(?1, 'steps', ?1, ?1, 'done', 1, ?2, 900)",
                    rusqlite::params![id, created],
                )
            });
        }
        let listed = r(&store, |db| list(db, ALL, Language::English, 1_000))
            .into_iter()
            .map(|job| job.id);
        listed.collect::<Vec<_>>()
    };
    let order = ["newest", "newer", "older", "oldest"];
    assert_eq!(ended([("oldest", 1), ("older", 2), ("newer", 3), ("newest", 4)]), order);
    assert_eq!(ended([("newer", 3), ("oldest", 1), ("newest", 4), ("older", 2)]), order);
    assert_eq!(ended([("oldest", 1), ("older", 1), ("newer", 1), ("newest", 1)]), order);
}

#[test]
fn a_backup_job_writes_a_verified_snapshot_and_a_superseded_one_leaves_nothing() {
    let (dir, store) = store();
    let backups = dir.path().join("backups");
    let assets = dir.path().join("assets");
    fs::create_dir_all(backups.join(".wordperch-snapshot-123/originals")).unwrap();
    let plan = backup::Plan {
        directory: &backups,
        assets: &assets,
        origin: backup::Origin::Manual,
        keep: None,
    };
    let mut steps = Vec::new();
    let manifest = backup::run(&store, plan, &mut |done, total| {
        steps.push((done, total));
        true
    })
    .unwrap();
    assert_eq!(steps, [(1, 1), (1, 1)]);
    assert_eq!((manifest.format, manifest.originals.len()), (2, 0));
    let names: Vec<String> = fs::read_dir(&backups)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1, "the abandoned staging folder went: {names:?}");
    assert!(names[0].starts_with("wordperch-") && names[0].len() == "wordperch-20261217-201503".len());
    assert!(backups.join(&names[0]).join("originals").is_dir());
    let stopped = backup::run(&store, plan, &mut |_, _| false);
    assert_eq!(stopped, Err(backup::Ended::Superseded));
    assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
    w(&store, |tx| {
        tx.execute_batch(
                "INSERT INTO library_series(id) VALUES('series');
                 INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
                 VALUES('e','series','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','wp-epub-text-1');",
            )
    });
    let failed = backup::run(&store, plan, &mut |_, _| true);
    assert_eq!(failed, Err(backup::Ended::Failed("backup_check_failed")));
}

#[test]
fn a_backup_folder_is_named_for_when_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let at = 1_797_538_503;
    let first = backup::destination(dir.path(), at, backup::Origin::Manual);
    assert_eq!(first.file_name().unwrap(), "wordperch-20261217-201503");
    fs::create_dir(&first).unwrap();
    assert_eq!(
        backup::destination(dir.path(), at, backup::Origin::Manual)
            .file_name()
            .unwrap(),
        "wordperch-20261217-201503-2"
    );
}

#[test]
fn a_restart_resumes_what_a_dead_process_left_running_until_it_keeps_dying() {
    let (_dir, store) = store();
    for (id, kind) in [
        ("a", "pdf_pages"),
        ("b", "catalog_sync"),
        ("c", "unknown"),
        ("d", "backup"),
    ] {
        submit(&store, id, kind, id, None, 100);
    }
    w(&store, |tx| {
        tx.execute_batch(
            "UPDATE server_job SET state='running', run_token='dead', attempts=1, done=2, total=3, checkpoint='2'
                 WHERE id IN ('a','b','c');
             UPDATE server_job SET state='running', run_token='dead', attempts=5 WHERE id='d';",
        )
    });
    assert_eq!(w(&store, |tx| wordperch_jobs::recover(tx, 500)), 4);
    for id in ["a", "b", "c"] {
        let resumed = job(&store, id, ALL, 1_000);
        assert_eq!((resumed.state.as_str(), resumed.done), ("queued", 2), "{resumed:?}");
    }
    let given = job(&store, "d", ALL, 1_000);
    assert_eq!(
        (given.state.as_str(), given.failure.as_deref()),
        ("failed", Some("interrupted_repeatedly"))
    );
    assert!(given.advice.as_deref().unwrap().contains("5 times"));
    let claimed = claim(&store, "pdf_pages", "t", 600);
    assert_eq!(claimed.checkpoint.as_deref(), Some("2"));
    assert_eq!(w(&store, |tx| wordperch_jobs::recover(tx, 700)), 1);
}
