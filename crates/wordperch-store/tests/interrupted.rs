//! #11, the port of the Kotlin server's `InterruptedMigrationTest`: the process dies partway through an upgrade, at
//! every migration. The database must still be at the old schema or fully at the new one, and the next start must
//! finish the upgrade with the reader's data intact.
//!
//! A child process migrates with one extra SQL statement spliced into the migration being tested. That statement
//! calls a function that ends the process at once, as a power cut or `kill -9` would. A second child then migrates
//! normally, and the test reads what it left.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

#[path = "common/readers.rs"]
#[allow(dead_code, reason = "this test reads the facts, not the table lists")]
mod readers;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, MAIN_DB};
use wordperch_store::{DATABASE_FILE, Migration, Migrator, UPGRADE_COPY, checksum, migrations};

use readers::Rows;

const CHILD: &str = "WORDPERCH_STORE_TEST_CHILD";
/// The exit code of a child stopped by `wordperch_test_halt()`.
const HALTED: i32 = 86;
const STOP: &str = "SELECT wordperch_test_halt();";

struct Trial {
    version: usize,
    point: &'static str,
    state: PathBuf,
    expected: BTreeMap<&'static str, Rows>,
}

fn number(migration: &Migration) -> u64 {
    migration.version.as_str().parse().unwrap()
}

/// Where in migration `index` to stop, and the script that stops there. A migration in a transaction rolls back the
/// same way wherever it stops, so it stops at its end, with all its work done but not committed. Those that commit
/// their own work also stop after their first statement and just before they commit.
fn interruptions(migration: &Migration) -> Vec<(&'static str, String)> {
    let text = migration.sql;
    let mut points = vec![("at its end", format!("{}\n{STOP}\n", text.trim_end()))];
    if !migration.transactional {
        let lines: Vec<&str> = text.split('\n').collect();
        let first = lines
            .iter()
            .position(|l| !l.trim_start().starts_with("--") && l.trim_end().ends_with(';'))
            .unwrap();
        let release = lines
            .iter()
            .rposition(|l| l.trim_start().starts_with("RELEASE SAVEPOINT"))
            .unwrap();
        let spliced = |at: usize| [&lines[..at], &[STOP], &lines[at..]].concat().join("\n");
        points.push(("after its first statement", spliced(first + 1)));
        points.push(("before it commits", spliced(release)));
    }
    points
}

/// This build's migrations through `index`, with that one's SQL replaced.
fn through(index: usize, sql: String) -> Vec<Migration> {
    let sql: &'static str = Box::leak(sql.into_boxed_str());
    migrations()[..=index]
        .iter()
        .enumerate()
        .map(|(at, m)| {
            let text = if at == index { sql } else { m.sql };
            Migration {
                version: m.version.clone(),
                description: m.description,
                script: m.script,
                sql: text,
                transactional: m.transactional,
                checksum: checksum(text),
            }
        })
        .collect()
}

fn child_process(state: &Path, mode: &str, index: usize, point: &str) -> (i32, String) {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, mode)
        .env("WORDPERCH_STORE_TEST_STATE", state)
        .env("WORDPERCH_STORE_TEST_INDEX", index.to_string())
        .env("WORDPERCH_STORE_TEST_POINT", point)
        .output()
        .unwrap();
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), log)
}

/// Not a test of its own: the child process. `interrupt` migrates with `wordperch_test_halt()` spliced in, which
/// exits with [`HALTED`]; `start` migrates normally. It exits with 0, or 1 and the error.
#[test]
fn child() {
    let Ok(mode) = std::env::var(CHILD) else { return };
    let var = |name| std::env::var(name).unwrap();
    let state = PathBuf::from(var("WORDPERCH_STORE_TEST_STATE"));
    let assets = state.join("assets");
    let result = if mode == "start" {
        wordperch_store::migrate(&state, &assets).map(drop)
    } else {
        let index: usize = var("WORDPERCH_STORE_TEST_INDEX").parse().unwrap();
        let point = var("WORDPERCH_STORE_TEST_POINT");
        let (_, script) = interruptions(&migrations()[index])
            .into_iter()
            .find(|(name, _)| *name == point)
            .unwrap();
        let owned = through(index, script);
        let halting = |db: &Connection| {
            db.create_scalar_function(
                "wordperch_test_halt",
                0,
                FunctionFlags::SQLITE_UTF8,
                |_| -> rusqlite::Result<i64> { std::process::exit(HALTED) },
            )
        };
        Migrator::new(&state, &assets)
            .migrations(&owned)
            .on_connection(&halting)
            .run()
            .map(drop)
    };
    match result {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1)
        }
    }
}

#[test]
fn a_process_killed_during_any_migration_restarts_and_finishes() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("base");
    let mut expected = BTreeMap::new();
    let mut trials = Vec::new();
    for (index, migration) in migrations().iter().enumerate() {
        for (point, _) in interruptions(migration) {
            let state = root
                .path()
                .join(format!("trial-{}-{}", migration.version, point.replace(' ', "-")));
            std::fs::create_dir_all(&state).unwrap();
            if base.join(DATABASE_FILE).exists() {
                Connection::open(base.join(DATABASE_FILE))
                    .unwrap()
                    .backup(
                        MAIN_DB,
                        state.join(DATABASE_FILE),
                        None::<fn(rusqlite::backup::Progress)>,
                    )
                    .unwrap();
            }
            trials.push(Trial {
                version: index,
                point,
                state,
                expected: expected.clone(),
            });
        }
        Migrator::new(&base, &root.path().join("assets"))
            .target(&migration.version)
            .run()
            .unwrap();
        let db = Connection::open(base.join(DATABASE_FILE)).unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        readers::write(&db, number(migration));
        expected = readers::read(&db, number(migration));
    }
    let versions: std::collections::BTreeSet<_> = trials.iter().map(|t| t.version).collect();
    assert_eq!(versions.len(), migrations().len(), "every migration is interrupted");

    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 8));
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = trials
            .chunks(trials.len().div_ceil(workers))
            .map(|share| scope.spawn(move || share.iter().filter_map(check).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Kill one upgrade, migrate again with this build's migrations, and say what went wrong, if anything.
fn check(trial: &Trial) -> Option<String> {
    let migration = &migrations()[trial.version];
    let place = format!("V{} {}", migration.version, trial.point);
    let (halted, log) = child_process(&trial.state, "interrupt", trial.version, trial.point);
    if halted != HALTED {
        return Some(format!(
            "{place}: the upgrade was not interrupted (exit {halted})\n{log}"
        ));
    }
    let (finished, log) = child_process(&trial.state, "start", 0, "");
    if finished != 0 {
        return Some(format!("{place}: the next start failed\n{log}"));
    }
    let db = Connection::open(trial.state.join(DATABASE_FILE)).unwrap();
    let newest = migrations().last().unwrap();
    let mut problems = Vec::new();
    let last = readers::rows(
        &db,
        "SELECT CAST(version AS INTEGER), success FROM flyway_schema_history WHERE version IS NOT NULL
         ORDER BY installed_rank DESC LIMIT 1",
    );
    if last != [[Some(newest.version.to_string()), Some("1".to_owned())]] {
        problems.push(format!("the history ends at {last:?}"));
    }
    if readers::rows(&db, "SELECT count(*) FROM flyway_schema_history WHERE success=0") != [[Some("0".to_owned())]] {
        problems.push("a failed migration is recorded".to_owned());
    }
    if trial.state.join(UPGRADE_COPY).exists() {
        problems.push("the copy from before the upgrade is still there".to_owned());
    }
    let now = readers::read(&db, number(newest));
    for (name, rows) in &trial.expected {
        if now.get(name) != Some(rows) {
            problems.push(format!("the reader's {name}: {rows:?} became {:?}", now.get(name)));
        }
    }
    if readers::rows(&db, "PRAGMA integrity_check") != [[Some("ok".to_owned())]] {
        problems.push("the integrity check failed".to_owned());
    }
    if !readers::rows(&db, "PRAGMA foreign_key_check").is_empty() {
        problems.push("a foreign key is broken".to_owned());
    }
    (!problems.is_empty()).then(|| format!("{place}: {}", problems.join("; ")))
}
