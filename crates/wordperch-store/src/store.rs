//! Connections, the reader pool, the writer and its transactions.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};

use crate::error::StoreError;
use crate::history::{self, SchemaReport};

/// The database file's name in the server's state directory, as the Kotlin server names it.
pub const DATABASE_FILE: &str = "wordperch.sqlite3";

/// The copy of the database kept while it is upgraded, named as the Kotlin server named it. If it exists, an upgrade
/// stopped partway and the next start puts it back: nothing should serve from the database until then.
pub const UPGRADE_COPY: &str = "wordperch.before-upgrade.sqlite3";

/// The busy timeout the Kotlin server sets: how long a write waits for another connection's write lock.
pub const BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);

/// How a [`Store`] opens its connections.
#[derive(Clone, Copy, Debug)]
pub struct StoreOptions {
    /// The most read connections open at once. Kotlin keeps up to 8 idle connections.
    pub readers: usize,
    /// How long a connection waits for a lock another connection holds. Kotlin's is [`BUSY_TIMEOUT`].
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

/// The server's SQLite database, kept as the Kotlin server kept it so the archived server can still open it.
///
/// Every connection gets the settings the Kotlin store gives its own (`install/Installation.kt`): foreign keys on,
/// a busy timeout of 5 seconds and the WAL journal. The other settings keep SQLite's defaults, which the test
/// `connection_pragmas` checks against what a Kotlin connection reports (`tests/fixtures/store`).
///
/// - **Reads** run on a small pool of connections that are also `query_only`, so a read can never write.
/// - **Writes** run on one writer connection, one transaction at a time, each started with `BEGIN IMMEDIATE`. That
///   takes SQLite's write lock at the start, the way Kotlin's transactions did, so two connections' writes never
///   deadlock: one waits up to the busy timeout for the other. Keep each write short: a write waiting longer than
///   5 seconds fails with `storage_unavailable`.
///
/// The API is synchronous. The HTTP layer calls it through `tokio::task::spawn_blocking`.
///
/// [`crate::migrate`] creates and migrates the database first; this store only checks the schema, with
/// [`Store::verify`], and never creates a database: [`Store::open`] refuses a file that doesn't exist.
///
/// The pool is a `Mutex` and a `Condvar` from the standard library rather than a pool crate: it only has to hand
/// out at most [`StoreOptions::readers`] connections, keep the ones given back cleanly and drop the rest, which
/// takes a few dozen lines and no dependency.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    options: StoreOptions,
    readers: Mutex<Readers>,
    returned: Condvar,
    writer: Mutex<Connection>,
}

#[derive(Debug, Default)]
struct Readers {
    idle: Vec<Connection>,
    open: usize,
}

impl Store {
    /// Opens the database file at `path` with the default options. The file must exist.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with(path, StoreOptions::default())
    }

    /// Opens the database file at `path`. The file must exist. The writer connection is opened at once, so a
    /// missing or unreadable database fails here; read connections are opened when first needed.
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
        })
    }

    /// The database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Runs `read` on a read connection. It waits for one if all [`StoreOptions::readers`] are in use.
    ///
    /// The connection is `query_only`. It goes back to the pool only if `read` left no transaction open; otherwise
    /// it is closed, so no connection keeps an old snapshot of the database.
    pub fn read<T, E>(&self, read: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, E>
    where
        E: From<StoreError>,
    {
        let lease = self.lease()?;
        read(lease.connection())
    }

    /// Runs `write` in a transaction on the writer connection, started with `BEGIN IMMEDIATE`. It commits if
    /// `write` returns `Ok` and rolls back if it returns `Err` or panics.
    ///
    /// Writes from this process run one at a time. Against another process's writes (a command line's), SQLite's
    /// lock and the busy timeout decide: if it holds the lock past the timeout, this returns [`StoreError::Busy`].
    ///
    /// Unlike Kotlin's `Store.transaction`, this is not reentrant: calling `write` again from inside `write` blocks
    /// forever. Use the transaction you were given.
    pub fn write<T, E>(&self, write: impl FnOnce(&Transaction<'_>) -> Result<T, E>) -> Result<T, E>
    where
        E: From<StoreError>,
    {
        let mut writer = lock(&self.writer);
        if !writer.is_autocommit() {
            // A rollback that failed after an earlier write left its transaction open: end it before starting another.
            writer.execute_batch("ROLLBACK").map_err(StoreError::from)?;
        }
        let transaction = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::from)?;
        let value = write(&transaction)?;
        transaction.commit().map_err(StoreError::from)?;
        Ok(value)
    }

    /// Whether the database answers and has its installation row, as Kotlin's `Store.healthy()` checks for
    /// `/health/ready`. `Ok(false)` means the row is missing; `Err` means SQLite failed. The server answers both with
    /// `503 storage_unavailable`, as Kotlin did.
    pub fn healthy(&self) -> Result<bool, StoreError> {
        self.read(|db| {
            Ok(db
                .query_row("SELECT 1 FROM installation WHERE singleton=1", [], |_| Ok(()))
                .optional()?
                .is_some())
        })
    }

    /// Checks the database's Flyway history against the migrations this build carries, and reports its schema
    /// version. It writes nothing. See [`SchemaReport`] for what passes.
    pub fn verify(&self) -> Result<SchemaReport<'static>, StoreError> {
        self.read(history::verify)
    }

    /// Copies the database to `destination`, a new file readable only by its owner, with SQLite's online backup.
    /// The copy is one consistent snapshot. In WAL mode it doesn't hold up writers.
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
                    _ => Err(StoreError::Busy(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                        Some("the backup could not read the whole database".to_owned()),
                    ))),
                })
            });
        if copied.is_err() {
            // Leave no partial copy that could pass for a backup. Removing it is best effort: the error says what failed.
            let _ = std::fs::remove_file(destination);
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
                return match connect(&self.path, &self.options, Role::Reader) {
                    Ok(connection) => Ok(Lease {
                        store: self,
                        connection: Some(connection),
                    }),
                    Err(error) => {
                        self.closed();
                        Err(error)
                    }
                };
            }
            readers = self.returned.wait(readers).unwrap_or_else(PoisonError::into_inner);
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

    /// The number of read connections open, idle or in use.
    #[cfg(test)]
    fn readers_open(&self) -> usize {
        lock(&self.readers).open
    }
}

/// A read connection on loan. Dropping it gives the connection back, or closes it if its caller panicked.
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

/// A poisoned lock only means another caller panicked. The pool's counts and the writer's connection stay valid:
/// a panicking write's transaction was rolled back when it was dropped.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a connection is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// A read connection of the pool: `query_only`.
    Reader,
    /// The writer.
    Writer,
    /// The migration's connection, the only one that creates the database if it is missing.
    Migrator,
}

/// Opens a connection with the Kotlin store's settings. Only [`Role::Migrator`] creates the database.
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
    // What Kotlin's SQLiteConfig sets: enforceForeignKeys(true), setBusyTimeout(5_000), setJournalMode(WAL).
    // setTransactionMode(IMMEDIATE) is the writer's BEGIN IMMEDIATE.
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
    if role == Role::Reader {
        connection.pragma_update(None, "query_only", true).map_err(open)?;
    }
    Ok(connection)
}

/// Creates `path` as a new, empty file only its owner can read and write. Fails if it exists.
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
            let _: Result = store.write(|tx| {
                tx.execute("INSERT INTO t VALUES (1)", [])?;
                panic!("the write fails");
            });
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
    fn readers_never_exceed_the_limit() -> Result {
        let (_dir, store) = store(2)?;
        let store = Arc::new(store);
        let busy = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (store, busy, most) = (Arc::clone(&store), Arc::clone(&busy), Arc::clone(&most));
                std::thread::spawn(move || {
                    store.read(|db| {
                        let now = busy.fetch_add(1, Ordering::SeqCst) + 1;
                        most.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        busy.fetch_sub(1, Ordering::SeqCst);
                        Ok::<_, StoreError>(db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))?)
                    })
                })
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
        // Another process's write, holding SQLite's write lock.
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
