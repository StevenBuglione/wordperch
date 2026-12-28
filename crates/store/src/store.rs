use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};

use crate::error::StoreError;
use crate::history::{self, SchemaReport};

pub const DATABASE_FILE: &str = "wordperch.sqlite3";

pub const UPGRADE_COPY: &str = "wordperch.before-upgrade.sqlite3";

pub const BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);

#[derive(Clone, Copy, Debug)]
pub struct StoreOptions {
    pub readers: usize,
    pub busy_timeout: Duration,
}

impl Default for StoreOptions {
    fn default() -> Self {
        Self {
            readers: 8,
            busy_timeout: BUSY_TIMEOUT,
        }
    }
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    options: StoreOptions,
    readers: Mutex<Readers>,
    returned: Condvar,
    writer: Mutex<Connection>,
    watcher: Mutex<Option<Connection>>,
}

#[derive(Debug, Default)]
struct Readers {
    idle: Vec<Connection>,
    open: usize,
}

pub fn at_one_moment<T, E>(db: &Connection, read: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, E>
where
    E: From<StoreError>,
{
    if !db.is_autocommit() {
        return read(db);
    }
    let held = db.unchecked_transaction().map_err(StoreError::from)?;
    read(&held)
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with(path, StoreOptions::default())
    }

    pub fn open_with(path: impl AsRef<Path>, options: StoreOptions) -> Result<Self, StoreError> {
        let path = path.as_ref().to_owned();
        let writer = connect(&path, &options, Role::Writer)?;
        Ok(Self {
            path,
            options: StoreOptions {
                readers: options.readers.max(1),
                ..options
            },
            readers: Mutex::default(),
            returned: Condvar::new(),
            writer: Mutex::new(writer),
            watcher: Mutex::default(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read<T, E>(&self, read: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, E>
    where
        E: From<StoreError>,
    {
        let lease = self.lease()?;
        wordperch_signals::metric::read();
        read(lease.connection())
    }

    pub fn write<T, E>(&self, write: impl FnOnce(&Transaction<'_>) -> Result<T, E>) -> Result<T, E>
    where
        E: From<StoreError>,
    {
        let started = Instant::now();
        let mut writer = lock(&self.writer);
        if !writer.is_autocommit() {
            writer.execute_batch("ROLLBACK").map_err(StoreError::from)?;
        }
        let transaction = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::from)?;
        let value = write(&transaction)?;
        transaction.commit().map_err(StoreError::from)?;
        wordperch_signals::metric::write(started.elapsed());
        Ok(value)
    }

    pub fn data_version(&self) -> Result<i64, StoreError> {
        let mut watcher = lock(&self.watcher);
        let db = match &mut *watcher {
            Some(db) => db,
            empty @ None => empty.insert(connect(&self.path, &self.options, Role::Reader)?),
        };
        Ok(db
            .prepare_cached("PRAGMA data_version")?
            .query_row([], |row| row.get(0))?)
    }

    pub fn healthy(&self) -> Result<bool, StoreError> {
        self.read(|db| {
            Ok(db
                .query_row("SELECT 1 FROM installation WHERE singleton=1", [], |_| Ok(()))
                .optional()?
                .is_some())
        })
    }

    pub fn verify(&self) -> Result<SchemaReport<'static>, StoreError> {
        self.read(history::verify)
    }

    pub fn backup(&self, destination: impl AsRef<Path>) -> Result<(), StoreError> {
        let destination = destination.as_ref();
        create_private(destination).map_err(|source| StoreError::Backup {
            path: destination.to_owned(),
            source,
        })?;
        let copied = Connection::open_with_flags(destination, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|source| StoreError::Open {
                path: destination.to_owned(),
                source,
            })
            .and_then(|mut copy| {
                self.read(|db| match Backup::new(db, &mut copy)?.step(-1)? {
                    StepResult::Done => Ok(()),
                    StepResult::More | StepResult::Busy | StepResult::Locked | _ => {
                        Err(StoreError::Busy(rusqlite::Error::SqliteFailure(
                            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                            Some("the backup could not read the whole database".to_owned()),
                        )))
                    }
                })
            });
        if copied.is_err() {
            drop(std::fs::remove_file(destination));
        }
        copied
    }

    fn lease(&self) -> Result<Lease<'_>, StoreError> {
        let mut readers = lock(&self.readers);
        loop {
            if let Some(connection) = readers.idle.pop() {
                return Ok(Lease {
                    store: self,
                    connection: Some(connection),
                });
            }
            if readers.open < self.options.readers {
                readers.open += 1;
                drop(readers);
                return self.open_reader();
            }
            readers = self.returned.wait(readers).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn open_reader(&self) -> Result<Lease<'_>, StoreError> {
        match connect(&self.path, &self.options, Role::Reader) {
            Ok(connection) => Ok(Lease {
                store: self,
                connection: Some(connection),
            }),
            Err(error) => {
                self.closed();
                Err(error)
            }
        }
    }

    fn give_back(&self, connection: Connection) {
        if connection.is_autocommit() {
            lock(&self.readers).idle.push(connection);
            self.returned.notify_one();
        } else {
            drop(connection);
            self.closed();
        }
    }

    fn closed(&self) {
        lock(&self.readers).open -= 1;
        self.returned.notify_one();
    }

    #[cfg(test)]
    fn readers_open(&self) -> usize {
        lock(&self.readers).open
    }
}

struct Lease<'a> {
    store: &'a Store,
    connection: Option<Connection>,
}

impl Lease<'_> {
    fn connection(&self) -> &Connection {
        self.connection
            .as_ref()
            .unwrap_or_else(|| unreachable!("a lease holds its connection until dropped"))
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.take() {
            if std::thread::panicking() {
                drop(connection);
                self.store.closed();
            } else {
                self.store.give_back(connection);
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

const STATEMENTS: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Reader,
    Writer,
    Migrator,
}

pub(crate) fn connect(path: &Path, options: &StoreOptions, role: Role) -> Result<Connection, StoreError> {
    let open = |source| StoreError::Open {
        path: path.to_owned(),
        source,
    };
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI;
    if role == Role::Migrator {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let connection = Connection::open_with_flags(path, flags).map_err(open)?;
    connection.busy_timeout(options.busy_timeout).map_err(open)?;
    connection.pragma_update(None, "foreign_keys", true).map_err(open)?;
    let journal: String = connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .map_err(open)?;
    if !journal.eq_ignore_ascii_case("wal") {
        return Err(open(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(format!("the database stayed in journal mode {journal}, not WAL")),
        )));
    }
    crate::filing::register(&connection).map_err(open)?;
    connection.set_prepared_statement_cache_capacity(STATEMENTS);
    if role == Role::Reader {
        connection.pragma_update(None, "query_only", true).map_err(open)?;
    }
    Ok(connection)
}

fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    type Result<T = ()> = std::result::Result<T, StoreError>;

    fn store(readers: usize) -> Result<(tempfile::TempDir, Store)> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DATABASE_FILE);
        Connection::open(&path)?.execute_batch(
            "CREATE TABLE installation(singleton INTEGER PRIMARY KEY CHECK(singleton=1), id TEXT);
             CREATE TABLE t(v INTEGER);",
        )?;
        let store = Store::open_with(
            &path,
            StoreOptions {
                readers,
                ..StoreOptions::default()
            },
        )?;
        Ok((dir, store))
    }

    fn count(store: &Store) -> Result<i64> {
        store.read(|db| Ok(db.query_row("SELECT count(*) FROM t", [], |row| row.get(0))?))
    }

    fn hold_a_reader(db: &Connection, busy: &AtomicUsize, most: &AtomicUsize) -> Result<i64> {
        let now = busy.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        #[expect(clippy::disallowed_methods, reason = "a test thread holds the reader open")]
        std::thread::sleep(Duration::from_millis(20));
        busy.fetch_sub(1, Ordering::SeqCst);
        Ok(db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))?)
    }

    #[test]
    fn a_missing_database_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DATABASE_FILE);
        assert!(matches!(Store::open(&path), Err(StoreError::Open { .. })));
        assert!(!path.exists());
    }

    #[test]
    fn healthy_needs_the_installation_row() -> Result {
        let (_dir, store) = store(2)?;
        assert!(!store.healthy()?);
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO installation VALUES (1, 'x')", [])?))?;
        assert!(store.healthy()?);
        Ok(())
    }

    #[test]
    fn a_write_commits_on_ok_and_rolls_back_on_err() -> Result {
        let (_dir, store) = store(2)?;
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO t VALUES (1)", [])?))?;
        let failed: Result<()> = store.write(|tx| {
            tx.execute("INSERT INTO t VALUES (2)", [])?;
            Err(StoreError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
        });
        assert!(failed.is_err());
        assert_eq!(count(&store)?, 1);
        Ok(())
    }

    #[test]
    fn a_panicking_write_rolls_back_and_the_writer_still_works() -> Result {
        let (_dir, store) = store(2)?;
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let written: Result = store.write(|tx| {
                tx.execute("INSERT INTO t VALUES (1)", [])?;
                panic!("the write fails");
            });
            drop(written);
        }));
        assert!(panicked.is_err());
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO t VALUES (2)", [])?))?;
        assert_eq!(count(&store)?, 1);
        Ok(())
    }

    #[test]
    fn a_read_cannot_write() -> Result {
        let (_dir, store) = store(2)?;
        let attempt: Result<usize> = store.read(|db| Ok(db.execute("INSERT INTO t VALUES (1)", [])?));
        assert!(attempt.is_err());
        assert_eq!(count(&store)?, 0);
        Ok(())
    }

    #[test]
    fn a_reader_left_in_a_transaction_is_closed_not_kept() -> Result {
        let (_dir, store) = store(2)?;
        store.read(|db| Ok::<_, StoreError>(db.execute_batch("BEGIN")?))?;
        assert_eq!(store.readers_open(), 0);
        count(&store)?;
        assert_eq!(store.readers_open(), 1, "a clean reader is kept");
        Ok(())
    }

    #[test]
    fn readers_see_every_committed_write() -> Result {
        let (_dir, store) = store(2)?;
        assert_eq!(count(&store)?, 0);
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO t VALUES (1)", [])?))?;
        assert_eq!(count(&store)?, 1);
        Ok(())
    }

    #[test]
    fn the_data_version_moves_with_every_commit_and_only_then() -> Result {
        let (dir, store) = store(2)?;
        let insert = "INSERT INTO t VALUES (1)";
        let mut last = store.data_version()?;
        let mut moved = |store: &Store| -> Result<bool> {
            let now = store.data_version()?;
            Ok(std::mem::replace(&mut last, now) != now)
        };
        count(&store)?;
        assert!(!moved(&store)?, "a read changes nothing");
        store.write(|tx| Ok::<_, StoreError>(tx.execute(insert, [])?))?;
        assert!(moved(&store)?, "its own write");
        let failed: Result<()> = store.write(|tx| {
            tx.execute(insert, [])?;
            Err(StoreError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
        });
        assert!(failed.is_err() && !moved(&store)?, "a write rolled back");
        let other = Connection::open(dir.path().join(DATABASE_FILE))?;
        other.execute_batch("BEGIN IMMEDIATE; INSERT INTO t VALUES (2);")?;
        assert!(!moved(&store)?, "not committed yet");
        other.execute_batch("COMMIT")?;
        assert!(moved(&store)?, "another connection's write");
        other.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); INSERT INTO t VALUES (3);")?;
        assert!(moved(&store)?, "a write after the log was emptied");
        Ok(())
    }

    #[test]
    fn readers_never_exceed_the_limit() -> Result {
        let (_dir, store) = store(2)?;
        let store = Arc::new(store);
        let busy = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (store, busy, most) = (Arc::clone(&store), Arc::clone(&busy), Arc::clone(&most));
                std::thread::spawn(move || store.read(|db| hold_a_reader(db, &busy, &most)))
            })
            .collect();
        for thread in threads {
            assert!(matches!(thread.join(), Ok(Ok(1))));
        }
        assert!(most.load(Ordering::SeqCst) <= 2);
        assert!(store.readers_open() <= 2);
        Ok(())
    }

    #[test]
    fn a_write_waits_out_another_connection_then_reports_busy() -> Result {
        let (dir, first) = store(1)?;
        let store = Store::open_with(
            first.path(),
            StoreOptions {
                readers: 1,
                busy_timeout: Duration::from_millis(50),
            },
        )?;
        let other = Connection::open(dir.path().join(DATABASE_FILE))?;
        other.execute_batch("BEGIN IMMEDIATE; INSERT INTO t VALUES (1);")?;
        let blocked: Result<usize> = store.write(|tx| Ok(tx.execute("INSERT INTO t VALUES (2)", [])?));
        assert!(blocked.as_ref().is_err_and(StoreError::is_busy), "{blocked:?}");
        other.execute_batch("COMMIT")?;
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO t VALUES (2)", [])?))?;
        assert_eq!(count(&store)?, 2);
        Ok(())
    }

    #[test]
    fn a_backup_is_a_private_copy_and_never_overwrites() -> Result {
        let (dir, store) = store(1)?;
        store.write(|tx| Ok::<_, StoreError>(tx.execute("INSERT INTO t VALUES (7)", [])?))?;
        let copy = dir.path().join("copy.sqlite3");
        store.backup(&copy)?;
        let value: i64 = Connection::open(&copy)?.query_row("SELECT v FROM t", [], |row| row.get(0))?;
        assert_eq!(value, 7);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&copy).map(|m| m.permissions().mode() & 0o777).ok();
            assert_eq!(mode, Some(0o600));
        }
        assert!(matches!(store.backup(&copy), Err(StoreError::Backup { .. })));
        Ok(())
    }
}
