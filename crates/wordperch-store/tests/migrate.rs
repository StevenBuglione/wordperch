//! `migrate` against what Flyway does for the Kotlin store (`tests/fixtures/store`), and what it does when the
//! database or its folder is in a state it must refuse or recover from.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers in common/ fail the test the way a test would"
)]

mod common;
#[path = "common/schema.rs"]
mod schema;

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::Value;
use wordperch_store::{
    DATABASE_FILE, MigrateError, Migration, Migrator, SCHEMA_LOCK, SchemaError, SchemaVersion, UPGRADE_COPY, checksum,
    migrate, migrations,
};

/// A state and an assets folder in a temporary folder.
struct Install {
    _dir: tempfile::TempDir,
    state: PathBuf,
    assets: PathBuf,
}

impl Install {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (state, assets) = (dir.path().join("state"), dir.path().join("assets"));
        Self {
            _dir: dir,
            state,
            assets,
        }
    }

    /// A state folder holding a database Flyway migrated through the first `count` migrations, as the Kotlin store
    /// left it (`common::migrated`).
    fn flyway(count: usize) -> Self {
        let install = Self::new();
        std::fs::create_dir_all(&install.state).unwrap();
        common::migrated(&install.state, count);
        install
    }

    fn database(&self) -> PathBuf {
        self.state.join(DATABASE_FILE)
    }

    fn db(&self) -> Connection {
        Connection::open(self.database()).unwrap()
    }

    fn migrate(&self) -> Result<wordperch_store::Migrated, MigrateError> {
        migrate(&self.state, &self.assets)
    }
}

fn scalar(db: &Connection, sql: &str) -> String {
    db.query_row(sql, [], |row| row.get::<_, rusqlite::types::Value>(0))
        .map(|value| match value {
            rusqlite::types::Value::Integer(n) => n.to_string(),
            rusqlite::types::Value::Text(t) => t,
            other => format!("{other:?}"),
        })
        .unwrap()
}

/// The migrations an older build carried: this build's first `count`.
fn older(count: usize) -> &'static [Migration] {
    &migrations()[..count]
}

/// This build's migrations with `version`'s SQL replaced, leaked for the life of the test.
fn replaced(version: &str, sql: impl Fn(&str) -> String) -> Vec<Migration> {
    migrations()
        .iter()
        .map(|m| {
            let text: &'static str = if m.version.as_str() == version {
                Box::leak(sql(m.sql).into_boxed_str())
            } else {
                m.sql
            };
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

#[test]
fn a_new_database_is_what_flyway_makes() {
    let install = Install::new();
    let migrated = install.migrate().unwrap();
    assert_eq!(migrated.applied, migrations().len());
    assert_eq!(migrated.version.as_ref(), Some(&migrations().last().unwrap().version));
    assert!(!migrated.restored);

    let db = install.db();
    let expected = schema::fixture("schema.json");
    assert_eq!(Value::Array(schema::schema(&db)), expected["schema"]);
    assert_eq!(
        Some(schema::digest(&schema::schema(&db)).as_str()),
        expected["steps"].as_array().unwrap().last().unwrap()["sha256"].as_str(),
        "the last step's digest"
    );
    for (name, value) in expected["database"].as_object().unwrap() {
        assert_eq!(
            Some(scalar(&db, &format!("PRAGMA {name}")).as_str()),
            value.as_str(),
            "PRAGMA {name}"
        );
    }
    let table = schema::fixture("flyway-table.json");
    let history_schema: Vec<_> = schema::schema(&db)
        .into_iter()
        .filter(|entry| entry["tbl_name"] == "flyway_schema_history")
        .collect();
    assert_eq!(
        Value::Array(history_schema),
        table["schema"],
        "Flyway's history table and index"
    );
    assert_eq!(
        Value::Array(schema::history(&db)),
        table["rows"],
        "Flyway's rows, column by column"
    );

    // The installation row, a random UUID as Java writes it, made once.
    let id = scalar(&db, "SELECT id FROM installation WHERE singleton=1");
    assert_eq!(id.len(), 36, "{id}");
    assert_eq!(scalar(&db, "SELECT owner IS NULL FROM installation"), "1");
    assert!(install.state.join(SCHEMA_LOCK).is_file());
    assert!(!install.state.join(UPGRADE_COPY).exists());
    assert!(install.assets.is_dir());

    let again = install.migrate().unwrap();
    assert_eq!(again.applied, 0);
    assert_eq!(scalar(&db, "SELECT id FROM installation"), id);
    assert_eq!(
        scalar(&db, "SELECT count(*) FROM flyway_schema_history"),
        migrations().len().to_string()
    );
}

/// Every database Flyway left at an older version, the empty one included, is finished to the same schema and
/// history as a new one, and keeps the history Flyway wrote. Several at once, without waiting for the disk.
#[test]
fn every_database_flyway_left_at_an_older_version_is_finished() {
    let expected = schema::fixture("schema.json");
    let rows = schema::fixture("flyway-table.json")["rows"].clone();
    let counts: Vec<usize> = (0..=migrations().len()).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 8));
    std::thread::scope(|scope| {
        for share in counts.chunks(counts.len().div_ceil(workers)) {
            let (expected, rows) = (&expected, &rows);
            scope.spawn(move || {
                for &count in share {
                    let install = Install::flyway(count);
                    let quick = |db: &Connection| db.pragma_update(None, "synchronous", "OFF");
                    let migrated = Migrator::new(&install.state, &install.assets)
                        .on_connection(&quick)
                        .run()
                        .unwrap();
                    assert_eq!(migrated.applied, migrations().len() - count, "from {count}");
                    let db = install.db();
                    assert_eq!(Value::Array(schema::schema(&db)), expected["schema"], "from {count}");
                    assert_eq!(Value::Array(schema::history(&db)), *rows, "from {count}");
                    assert!(!install.state.join(UPGRADE_COPY).exists());
                }
            });
        }
    });
}

#[test]
fn a_newer_database_is_refused_and_left_byte_for_byte() {
    let install = Install::new();
    install.migrate().unwrap();
    let before = std::fs::read(install.database()).unwrap();
    let previous = migrations().len() - 1;
    let error = Migrator::new(&install.state, &install.assets)
        .migrations(older(previous))
        .run()
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "This database is at schema {}, made by a newer WordPerch. This build reads schema {} at most. Nothing \
             was changed. Start the newer build, or restore a backup from before that upgrade together with the \
             build that made it.",
            migrations()[previous].version,
            migrations()[previous - 1].version
        )
    );
    assert!(matches!(error.schema(), Some(SchemaError::Newer { .. })));
    assert_eq!(std::fs::read(install.database()).unwrap(), before);
    assert!(!install.state.join(UPGRADE_COPY).exists());
}

#[test]
fn an_older_build_opens_its_own_schema_and_this_one_upgrades_it() {
    let install = Install::new();
    let previous = migrations().len() - 1;
    let migrated = Migrator::new(&install.state, &install.assets)
        .migrations(older(previous))
        .run()
        .unwrap();
    assert_eq!(migrated.version.as_ref(), Some(&migrations()[previous - 1].version));
    let migrated = install.migrate().unwrap();
    assert_eq!(migrated.applied, 1);
    assert_eq!(migrated.version.as_ref(), Some(&migrations()[previous].version));
}

#[test]
fn a_database_with_tables_but_no_history_is_refused() {
    let install = Install::new();
    std::fs::create_dir_all(&install.state).unwrap();
    install.db().execute_batch("CREATE TABLE t(v)").unwrap();
    let error = install.migrate().unwrap_err();
    assert!(matches!(error, MigrateError::Unrecorded), "{error}");
    assert_eq!(scalar(&install.db(), "SELECT count(*) FROM sqlite_schema"), "1");
}

#[test]
fn a_migration_changed_since_it_was_applied_is_refused() {
    let install = Install::flyway(40);
    install
        .db()
        .execute(
            "UPDATE flyway_schema_history SET checksum = 12345 WHERE version = '12'",
            [],
        )
        .unwrap();
    let error = install.migrate().unwrap_err();
    assert!(matches!(error.schema(), Some(SchemaError::Checksum { .. })), "{error}");
    assert_eq!(
        scalar(&install.db(), "SELECT max(installed_rank) FROM flyway_schema_history"),
        "40"
    );
    // As in Kotlin, the copy from before the upgrade is kept; putting it back changes nothing.
    assert!(install.state.join(UPGRADE_COPY).exists());
    assert!(install.migrate().is_err());
}

/// The copy from before an upgrade that stopped partway is put back over whatever the upgrade left, then the
/// upgrade runs again.
#[test]
fn a_copy_left_by_an_interrupted_upgrade_is_put_back_first() {
    let install = Install::flyway(40);
    install
        .db()
        .execute("INSERT INTO installation(singleton, id) VALUES (1, 'kept')", [])
        .unwrap();
    std::fs::copy(install.database(), install.state.join(UPGRADE_COPY)).unwrap();
    // What a stopped upgrade could leave: some of the next migration's work, and changes after the copy was made.
    install
        .db()
        .execute_batch("CREATE TABLE half_done(v); UPDATE installation SET id = 'changed';")
        .unwrap();
    std::fs::write(install.state.join(format!("{UPGRADE_COPY}.partial")), b"not a database").unwrap();

    let migrated = install.migrate().unwrap();
    assert!(migrated.restored);
    assert_eq!(migrated.applied, migrations().len() - 40);
    let db = install.db();
    assert_eq!(
        Value::Array(schema::schema(&db)),
        schema::fixture("schema.json")["schema"]
    );
    assert_eq!(scalar(&db, "SELECT id FROM installation"), "kept");
    assert!(!install.state.join(UPGRADE_COPY).exists());
    assert!(!install.state.join(format!("{UPGRADE_COPY}.partial")).exists());
}

/// A migration outside a transaction that fails is undone and recorded as failed, as Flyway records it; the copy
/// stays, and the next start puts it back and finishes.
#[test]
fn a_failed_migration_outside_a_transaction_is_recorded_and_the_next_start_finishes() {
    let install = Install::flyway(7);
    let broken = replaced("8", |sql| {
        sql.replace("RELEASE SAVEPOINT", "SELECT * FROM no_such_table;\nRELEASE SAVEPOINT")
    });
    let error = Migrator::new(&install.state, &install.assets)
        .migrations(&broken)
        .run()
        .unwrap_err();
    assert!(matches!(&error, MigrateError::Migration { script, .. } if script == "V8__library_source_generations.sql"));
    let db = install.db();
    assert_eq!(
        scalar(
            &db,
            "SELECT version || ':' || success FROM flyway_schema_history ORDER BY installed_rank DESC"
        ),
        "8:0"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT count(*) FROM sqlite_schema WHERE name = 'library_active_source'"
        ),
        "0"
    );
    assert!(install.state.join(UPGRADE_COPY).exists());
    // Flyway's rule refuses to migrate past a failed row, but the next start puts the copy back first.
    let migrated = install.migrate().unwrap();
    assert!(migrated.restored);
    assert_eq!(
        scalar(
            &install.db(),
            "SELECT count(*) FROM flyway_schema_history WHERE success = 0"
        ),
        "0"
    );
    assert_eq!(
        Value::Array(schema::schema(&install.db())),
        schema::fixture("schema.json")["schema"]
    );
}

/// A database that fills up mid-migration (`SQLITE_FULL`) rolls that migration back, keeps its copy, and the next
/// start finishes.
#[test]
fn a_full_disk_stops_the_migration_and_the_next_start_finishes() {
    let install = Install::flyway(20);
    let pages: i64 = install
        .db()
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    let full = move |db: &Connection| db.pragma_update(None, "max_page_count", pages + 2);
    let error = Migrator::new(&install.state, &install.assets)
        .on_connection(&full)
        .run()
        .unwrap_err();
    let MigrateError::Migration { source, .. } = &error else {
        panic!("{error}")
    };
    assert_eq!(
        source.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DiskFull),
        "{error}"
    );
    assert!(install.state.join(UPGRADE_COPY).exists());
    let migrated = install.migrate().unwrap();
    assert!(migrated.restored);
    assert_eq!(
        Value::Array(schema::schema(&install.db())),
        schema::fixture("schema.json")["schema"]
    );
}

/// Whether this process can write where its permissions say it can't (root can).
fn permissions_hold(folder: &Path) -> bool {
    std::fs::write(folder.join("probe"), b"").is_err()
}

#[test]
fn a_folder_that_cannot_be_written_is_refused() {
    let install = Install::flyway(10);
    std::fs::set_permissions(&install.state, std::fs::Permissions::from_mode(0o555)).unwrap();
    if permissions_hold(&install.state) {
        let before = std::fs::read(install.database()).unwrap();
        let error = install.migrate().unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("Grant the service write access to {}.", install.state.display())
        );
        assert_eq!(std::fs::read(install.database()).unwrap(), before);
        assert!(!install.state.join(SCHEMA_LOCK).exists());
    }
    std::fs::set_permissions(&install.state, std::fs::Permissions::from_mode(0o755)).unwrap();

    let blocked = Install::new();
    std::fs::create_dir_all(blocked.state.parent().unwrap().join("ro")).unwrap();
    let parent = blocked.state.parent().unwrap().join("ro");
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();
    if permissions_hold(&parent) {
        let error = migrate(&parent.join("state"), &blocked.assets).unwrap_err();
        assert!(matches!(error, MigrateError::Folder(_)), "{error}");
    }
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_database_that_cannot_be_written_is_left_as_it_was() {
    let install = Install::flyway(10);
    std::fs::set_permissions(install.database(), std::fs::Permissions::from_mode(0o444)).unwrap();
    if std::fs::OpenOptions::new()
        .write(true)
        .open(install.database())
        .is_err()
    {
        let before = std::fs::read(install.database()).unwrap();
        assert!(install.migrate().is_err());
        assert_eq!(std::fs::read(install.database()).unwrap(), before);
    }
}

const CHILD: &str = "WORDPERCH_STORE_TEST_CHILD";

/// Runs the test `child` below in a process of its own.
fn spawn(mode: &str, state: &Path, wrap: Option<&str>) -> Command {
    let exe = std::env::current_exe().unwrap();
    let mut command = match wrap {
        Some(shell) => {
            let mut command = Command::new("sh");
            command.args(["-c", &format!("{shell}; exec \"$0\" \"$@\"")]).arg(exe);
            command
        }
        None => Command::new(exe),
    };
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, mode)
        .env("WORDPERCH_STORE_TEST_STATE", state);
    command
}

/// Not a test of its own: the other process some tests need. `lock` holds the schema lock for two seconds; `migrate`
/// migrates. It exits with 0, or 1 and the error.
#[test]
fn child() {
    let Ok(mode) = std::env::var(CHILD) else { return };
    let state = PathBuf::from(std::env::var("WORDPERCH_STORE_TEST_STATE").unwrap());
    if mode == "lock" {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(state.join(SCHEMA_LOCK));
        rustix::fs::fcntl_lock(file.as_ref().unwrap(), rustix::fs::FlockOperation::LockExclusive).unwrap();
        std::fs::write(state.join("locked"), b"").unwrap();
        std::thread::sleep(Duration::from_secs(2));
        std::process::exit(0);
    }
    match migrate(&state, &state.join("assets")) {
        Ok(_) => std::process::exit(0),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1)
        }
    }
}

/// The schema lock is a POSIX record lock, the kind Kotlin's `FileChannel.lock()` takes: another process holding it
/// holds up the migration until it lets go.
#[test]
fn the_schema_lock_waits_for_another_process() {
    let install = Install::flyway(10);
    let mut holder = spawn("lock", &install.state, None).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !install.state.join("locked").exists() {
        assert!(Instant::now() < deadline, "the other process never took the lock");
        std::thread::sleep(Duration::from_millis(10));
    }
    let started = Instant::now();
    install.migrate().unwrap();
    assert!(
        started.elapsed() > Duration::from_millis(1000),
        "migrated after {:?}",
        started.elapsed()
    );
    assert!(holder.wait().unwrap().success());
}

/// No room for the copy from before the upgrade: nothing changes, no copy is left, and the next start upgrades.
/// The disk is "full" for the child process only: its files may not grow past 64 KiB (`ulimit -f`), which the
/// database already has.
#[test]
fn no_room_for_the_copy_changes_nothing() {
    let install = Install::flyway(50);
    let size = std::fs::metadata(install.database()).unwrap().len();
    assert!(size > 64 * 1024, "the database must be larger than the limit: {size}");
    let before = std::fs::read(install.database()).unwrap();
    let out = spawn("migrate", &install.state, Some("trap '' XFSZ; ulimit -f 64"))
        .env_remove("RUST_BACKTRACE")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("Could not copy the database before upgrading it (SQLite"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(install.database()).unwrap(), before);
    assert!(!install.state.join(UPGRADE_COPY).exists());
    assert!(!install.state.join(format!("{UPGRADE_COPY}.partial")).exists());
    let migrated = migrate(&install.state, &install.state.join("assets")).unwrap();
    assert_eq!(migrated.applied, migrations().len() - 50);
}

#[test]
fn a_target_stops_after_its_version_and_writes_no_installation_row() {
    let install = Install::new();
    let target = SchemaVersion::parse("12").unwrap();
    let migrated = Migrator::new(&install.state, &install.assets)
        .target(&target)
        .run()
        .unwrap();
    assert_eq!(migrated.version, Some(target));
    assert_eq!(scalar(&install.db(), "SELECT count(*) FROM installation"), "0");
    assert_eq!(
        scalar(&install.db(), "SELECT count(*) FROM flyway_schema_history"),
        "12"
    );
}
