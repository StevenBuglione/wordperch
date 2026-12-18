//! Creates and migrates the database, as the Kotlin server's `Store` did at every start (`install/Installation.kt`,
//! Flyway 13.13.0 with its defaults), so either server can open what the other left.
//!
//! The order is Kotlin's, step for step:
//!
//! 1. The state and assets folders are created and must be writable, and the state may not be on a network file
//!    system.
//! 2. The schema lock: this process's turn for the folder (one thread at a time), then a POSIX record lock (`fcntl`)
//!    on `<state>/.schema.lock`, the kind Java's `FileChannel.lock()` takes, so a Kotlin process and this one exclude
//!    each other.
//! 3. `upgradeFromCopy`: a leftover `.partial` copy is deleted; if the copy from before an upgrade exists, the last
//!    upgrade stopped partway and the copy is put back over the database; a database a newer build migrated is
//!    refused ([`SchemaError::Newer`]); if a migration is pending, the database is copied first; then the history is
//!    validated as Flyway validates it and each pending migration runs, each in its own transaction unless its
//!    `.sql.conf` turns that off, with a history row as Flyway writes it; then the copy is deleted.
//! 4. The installation row, if there is none.
//!
//! A failure leaves the copy, and the next start puts it back and tries again: the database is never served
//! half-migrated.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Component, Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Instant;

use rusqlite::backup::Progress;
use rusqlite::{Connection, MAIN_DB, TransactionBehavior, params};

use crate::error::{SchemaError, StoreError};
use crate::history;
use crate::migration::{Migration, SchemaVersion, migrations};
use crate::store::{DATABASE_FILE, Role, StoreOptions, UPGRADE_COPY, connect};

/// The lock file in the state folder that one migrating process holds.
pub const SCHEMA_LOCK: &str = ".schema.lock";

/// File systems SQLite's locking can't be trusted on, which the Kotlin store refuses.
const NETWORK_FILE_SYSTEMS: [&str; 7] = ["cifs", "smb", "smbfs", "nfs", "nfs4", "9p", "fuse.sshfs"];

/// Flyway's history table on SQLite, as Flyway 13 creates it (`tests/fixtures/store/flyway-table.json`). SQLite keeps
/// the text as written, so it must stay byte for byte.
const HISTORY_TABLE: &str = "CREATE TABLE \"flyway_schema_history\" (
    \"installed_rank\" INT NOT NULL PRIMARY KEY,
    \"version\" VARCHAR(50),
    \"description\" VARCHAR(200) NOT NULL,
    \"type\" VARCHAR(20) NOT NULL,
    \"script\" VARCHAR(1000) NOT NULL,
    \"checksum\" INT,
    \"installed_by\" VARCHAR(100) NOT NULL,
    \"installed_on\" TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f','now')),
    \"execution_time\" INT NOT NULL,
    \"success\" BOOLEAN NOT NULL
)";
const HISTORY_INDEX: &str = "CREATE INDEX \"flyway_schema_history_s_idx\" ON \"flyway_schema_history\" (\"success\")";

/// The state folders this process is migrating. A record lock doesn't exclude two threads of one process, so one
/// thread at a time takes it for each folder, as Kotlin's `migrationLock` made one thread at a time take it.
static MIGRATING: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static MIGRATED: Condvar = Condvar::new();

/// This process's turn to migrate the database in one state folder, until dropped.
struct Turn(PathBuf);

impl Turn {
    fn take(state: &Path) -> Result<Self, MigrateError> {
        let folder = fs::canonicalize(state).map_err(|source| MigrateError::File {
            action: "find",
            path: state.to_owned(),
            source,
        })?;
        let mut busy = MIGRATING.lock().unwrap_or_else(PoisonError::into_inner);
        while busy.contains(&folder) {
            busy = MIGRATED.wait(busy).unwrap_or_else(PoisonError::into_inner);
        }
        busy.insert(folder.clone());
        Ok(Self(folder))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        MIGRATING.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.0);
        MIGRATED.notify_all();
    }
}

/// Why the database could not be migrated. Each message is the Kotlin server's for the same failure, where it has
/// its own; a command prints it after "WordPerch could not start or run the command: " and exits with 1.
#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    /// A folder could not be created or isn't writable.
    #[error("Grant the service write access to {}.", .0.display())]
    Folder(PathBuf),
    /// The state folder is on a network file system.
    #[error("Move the active SQLite state from {} to a local filesystem.", .0.display())]
    Network(PathBuf),
    /// The copy from before an interrupted upgrade could not be put back.
    #[error(
        "Could not put back the database from before an interrupted upgrade (SQLite {code}). It is kept at {}.",
        copy.display()
    )]
    Restore {
        /// SQLite's result code.
        code: i32,
        /// The copy.
        copy: PathBuf,
    },
    /// The database could not be copied before the upgrade.
    #[error("Could not copy the database before upgrading it (SQLite {code}). Check free space in {}.", state.display())]
    Copy {
        /// SQLite's result code.
        code: i32,
        /// The state folder.
        state: PathBuf,
    },
    /// The database has tables but no migration history, which Flyway refuses without a baseline.
    #[error(
        "Found non-empty schema(s) \"main\" but no schema history table. Use baseline() or set baselineOnMigrate to \
         true to initialize the schema history table."
    )]
    Unrecorded,
    /// A migration failed. One that runs in a transaction changed nothing; one that doesn't is recorded as failed.
    #[error("Migration {script} failed: {source}")]
    Migration {
        /// The migration's file.
        script: String,
        /// What SQLite reported.
        #[source]
        source: rusqlite::Error,
    },
    /// The history doesn't match this build's migrations, or SQLite failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A file next to the database could not be written or removed.
    #[error("Could not {action} {}: {source}", path.display())]
    File {
        /// What was being done.
        action: &'static str,
        /// The file.
        path: PathBuf,
        /// What the file system reported.
        #[source]
        source: io::Error,
    },
}

impl From<SchemaError> for MigrateError {
    fn from(error: SchemaError) -> Self {
        Self::Store(error.into())
    }
}

impl From<rusqlite::Error> for MigrateError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(error.into())
    }
}

impl MigrateError {
    /// The schema error, if the history is what was refused.
    pub fn schema(&self) -> Option<&SchemaError> {
        match self {
            Self::Store(StoreError::Schema(error)) => Some(error),
            _ => None,
        }
    }
}

/// What a migration did.
#[derive(Debug)]
pub struct Migrated {
    /// The newest applied migration's version afterwards; `None` only for a build that carries no migration.
    pub version: Option<SchemaVersion>,
    /// How many migrations this run applied.
    pub applied: usize,
    /// Whether the copy from an interrupted upgrade was put back first.
    pub restored: bool,
}

/// The state and assets folders as the Kotlin server reads them: `WORDPERCH_STATE_DIR` (default `data/state`) and
/// `WORDPERCH_ASSETS_DIR` (default `data/assets`), made absolute and normalized. A command that needs the database
/// calls `migrate(&folders.state, &folders.assets)` with these; it needs no other server setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// The database's folder.
    pub state: PathBuf,
    /// The originals' folder.
    pub assets: PathBuf,
}

impl Folders {
    /// Reads both folders from the process environment.
    pub fn from_env() -> io::Result<Self> {
        Self::read(&|name| std::env::var(name).ok())
    }

    /// Reads both folders with `var`, as Kotlin's `Path(env[name] ?: default).toAbsolutePath().normalize()`.
    pub fn read(var: &dyn Fn(&str) -> Option<String>) -> io::Result<Self> {
        let folder = |name: &str, default: &str| {
            std::path::absolute(var(name).unwrap_or_else(|| default.into())).map(|path| normalized(&path))
        };
        Ok(Self {
            state: folder("WORDPERCH_STATE_DIR", "data/state")?,
            assets: folder("WORDPERCH_ASSETS_DIR", "data/assets")?,
        })
    }
}

/// `..` and `.` removed without reading the file system, as Java's `Path.normalize()` does.
pub(crate) fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Creates the database in `state` if it is missing and brings it to this build's newest migration, as the Kotlin
/// server's start did. See the module documentation for the order of work.
pub fn migrate(state: &Path, assets: &Path) -> Result<Migrated, MigrateError> {
    Migrator::new(state, assets).run()
}

/// A migration with other settings than [`migrate`]'s: another build's migrations, a target version, or a hook on the
/// connection. Tests use it to stand in for an older build and to stop a migration partway.
#[derive(Clone, Copy)]
pub struct Migrator<'a> {
    state: &'a Path,
    assets: &'a Path,
    migrations: &'a [Migration],
    target: Option<&'a SchemaVersion>,
    connected: Option<&'a Connected>,
}

/// A hook on the migration's connection ([`Migrator::on_connection`]).
pub type Connected = dyn Fn(&Connection) -> rusqlite::Result<()>;

impl std::fmt::Debug for Migrator<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Migrator")
            .field("state", &self.state)
            .field("assets", &self.assets)
            .field("migrations", &self.migrations.len())
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

impl<'a> Migrator<'a> {
    /// [`migrate`]'s settings: this build's migrations, all of them.
    pub fn new(state: &'a Path, assets: &'a Path) -> Self {
        Self {
            state,
            assets,
            migrations: migrations(),
            target: None,
            connected: None,
        }
    }

    /// Migrates with `migrations` in place of this build's, in version order: what another build carries.
    #[must_use]
    pub fn migrations(self, migrations: &'a [Migration]) -> Self {
        Self { migrations, ..self }
    }

    /// Stops after `version`, as Flyway's `target`. Like Flyway alone, it then writes no installation row.
    #[must_use]
    pub fn target(self, version: &'a SchemaVersion) -> Self {
        Self {
            target: Some(version),
            ..self
        }
    }

    /// Calls `connected` on the migration's connection once it is open, before anything is read.
    #[must_use]
    pub fn on_connection(self, connected: &'a Connected) -> Self {
        Self {
            connected: Some(connected),
            ..self
        }
    }

    /// Migrates. See [`migrate`].
    pub fn run(self) -> Result<Migrated, MigrateError> {
        writable(self.state)?;
        writable(self.assets)?;
        if let Some(kind) = file_system(self.state)
            && NETWORK_FILE_SYSTEMS.contains(&kind.as_str())
        {
            return Err(MigrateError::Network(self.state.to_owned()));
        }
        let _turn = Turn::take(self.state)?;
        let _lock = SchemaLock::take(self.state)?;
        let mut db = connect(
            &self.state.join(DATABASE_FILE),
            &StoreOptions::default(),
            Role::Migrator,
        )?;
        if let Some(connected) = self.connected {
            connected(&db)?;
        }
        let migrated = self.upgrade_from_copy(&mut db)?;
        if self.target.is_none() {
            db.execute(
                "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,?1)",
                [random_uuid()?],
            )?;
        }
        Ok(migrated)
    }

    /// Kotlin's `upgradeFromCopy`: so that a process stopped partway leaves a database the next start can finish.
    fn upgrade_from_copy(&self, db: &mut Connection) -> Result<Migrated, MigrateError> {
        let copy = self.state.join(UPGRADE_COPY);
        let partial = self.state.join(format!("{UPGRADE_COPY}.partial"));
        remove_if_present(&partial)?;
        let restored = copy.exists();
        if restored {
            db.restore(MAIN_DB, &copy, None::<fn(Progress)>)
                .map_err(|error| MigrateError::Restore {
                    code: result_code(&error),
                    copy: copy.clone(),
                })?;
        }
        let rows = history::history(db)?.unwrap_or_default();
        history::newer(&rows, self.migrations)?;
        if !history::pending(&rows, self.migrations, self.target)?.is_empty() && !copy.exists() {
            keep_copy(db, self.state, &partial, &copy)?;
        }
        let (version, applied) = self.flyway_migrate(db)?;
        remove_if_present(&copy)?;
        Ok(Migrated {
            version,
            applied,
            restored,
        })
    }

    /// Flyway's `migrate()`: the history table if it is missing, validation, then each pending migration.
    fn flyway_migrate(&self, db: &mut Connection) -> Result<(Option<SchemaVersion>, usize), MigrateError> {
        let rows = if let Some(rows) = history::history(db)? {
            rows
        } else {
            let objects: i64 = db.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' \
                 AND name <> 'android_metadata'",
                [],
                |row| row.get(0),
            )?;
            if objects > 0 {
                return Err(MigrateError::Unrecorded);
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(&format!("{HISTORY_TABLE};\n{HISTORY_INDEX};"))?;
            tx.commit()?;
            Vec::new()
        };
        let report = history::check(&rows, self.migrations)?;
        let mut version = report.version.clone();
        let mut applied = 0;
        for migration in report
            .pending
            .into_iter()
            .filter(|m| self.target.is_none_or(|target| m.version <= *target))
        {
            apply(db, migration)?;
            version = Some(migration.version.clone());
            applied += 1;
        }
        Ok((version, applied))
    }
}

/// Runs one migration as Flyway runs it and records it in the history.
fn apply(db: &mut Connection, migration: &Migration) -> Result<(), MigrateError> {
    let failed = |source| MigrateError::Migration {
        script: migration.script.to_owned(),
        source,
    };
    let started = Instant::now();
    if migration.transactional {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(migration.sql).map_err(failed)?;
        record(&tx, migration, started, true)?;
        tx.commit()?;
        return Ok(());
    }
    match db.execute_batch(migration.sql) {
        Ok(()) => Ok(record(db, migration, started, true)?),
        Err(error) => {
            // The migration's own transaction (its SAVEPOINT) may still be open: undo it, then record the failure,
            // as Flyway records a migration that ran outside its transaction. The copy from before the upgrade
            // stays, and the next start puts it back.
            if !db.is_autocommit() {
                let _ = db.execute_batch("ROLLBACK");
            }
            let _ = db.pragma_update(None, "foreign_keys", true);
            let _ = record(db, migration, started, false);
            Err(failed(error))
        }
    }
}

/// The history row Flyway writes: the next rank, `installed_by` empty (Flyway's user on SQLite), `installed_on` by
/// the table's default, the time taken in milliseconds and `success` as an integer.
fn record(db: &Connection, migration: &Migration, started: Instant, success: bool) -> rusqlite::Result<()> {
    let rank: i64 = db.query_row(
        "SELECT coalesce(max(\"installed_rank\"), 0) + 1 FROM \"flyway_schema_history\"",
        [],
        |row| row.get(0),
    )?;
    let millis = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
    db.execute(
        "INSERT INTO \"flyway_schema_history\" (\"installed_rank\", \"version\", \"description\", \"type\", \"script\", \
         \"checksum\", \"installed_by\", \"execution_time\", \"success\") VALUES (?1, ?2, ?3, 'SQL', ?4, ?5, '', ?6, ?7)",
        params![
            rank,
            migration.version.as_str(),
            migration.description,
            migration.script,
            migration.checksum,
            millis,
            success
        ],
    )?;
    Ok(())
}

/// The copy from before the upgrade: written beside it, made private, synced, then moved into place in one step.
fn keep_copy(db: &Connection, state: &Path, partial: &Path, copy: &Path) -> Result<(), MigrateError> {
    if let Err(error) = db.backup(MAIN_DB, partial, None::<fn(Progress)>) {
        // Kotlin leaves it for the next start to delete; nothing reads a partial copy either way.
        let _ = fs::remove_file(partial);
        return Err(MigrateError::Copy {
            code: result_code(&error),
            state: state.to_owned(),
        });
    }
    let file = |action, source| MigrateError::File {
        action,
        path: partial.to_owned(),
        source,
    };
    // Best effort, as in Kotlin: the state folder is the service's own.
    let _ = fs::set_permissions(partial, fs::Permissions::from_mode(0o600));
    OpenOptions::new()
        .write(true)
        .open(partial)
        .and_then(|f| f.sync_all())
        .map_err(|e| file("sync", e))?;
    fs::rename(partial, copy).map_err(|e| file("move", e))?;
    // Kotlin's atomic move doesn't sync the folder; doing so keeps the copy's name across a power cut too.
    let _ = File::open(state).and_then(|folder| folder.sync_all());
    Ok(())
}

/// SQLite's primary result code, as the Kotlin store's messages give it.
fn result_code(error: &rusqlite::Error) -> i32 {
    error.sqlite_error().map_or(1, |e| e.extended_code.get() & 0xff)
}

fn remove_if_present(path: &Path) -> Result<(), MigrateError> {
    match fs::remove_file(path) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(MigrateError::File {
            action: "remove",
            path: path.to_owned(),
            source,
        }),
        _ => Ok(()),
    }
}

/// Kotlin's `requireWritableDirectory`: created if missing, then a folder this process may write in.
fn writable(path: &Path) -> Result<(), MigrateError> {
    let refused = || MigrateError::Folder(path.to_owned());
    fs::create_dir_all(path).map_err(|_| refused())?;
    if !path.is_dir() || rustix::fs::access(path, rustix::fs::Access::WRITE_OK).is_err() {
        return Err(refused());
    }
    Ok(())
}

/// The type of the file system `path` is on, from the mount table, as Java's `Files.getFileStore(path).type()`
/// finds it: the last mount whose folder holds the path's real location. `None` if the table can't be read.
fn file_system(path: &Path) -> Option<String> {
    let real = fs::canonicalize(path).ok()?;
    let table = fs::read_to_string("/proc/self/mounts").ok()?;
    let mut found: Option<(usize, String)> = None;
    for line in table.lines() {
        let mut fields = line.split(' ');
        let (Some(_), Some(folder), Some(kind)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let folder = unescape(folder);
        let depth = Path::new(&folder).components().count();
        if real.starts_with(&folder) && found.as_ref().is_none_or(|(deepest, _)| depth >= *deepest) {
            found = Some((depth, kind.to_lowercase()));
        }
    }
    found.map(|(_, kind)| kind)
}

/// The mount table's escapes (`\040` for a space and so on) turned back into their bytes.
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let octal = bytes
            .get(i + 1..i + 4)
            .filter(|d| bytes[i] == b'\\' && d.iter().all(|b| (b'0'..=b'7').contains(b)));
        if let Some(digits) = octal {
            out.push(digits.iter().fold(0u8, |n, d| n.wrapping_mul(8).wrapping_add(d - b'0')));
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A random UUID (version 4) as Java's `UUID.randomUUID().toString()` writes it.
fn random_uuid() -> Result<String, MigrateError> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| MigrateError::File {
        action: "read randomness for",
        path: PathBuf::from("the installation ID"),
        source: io::Error::other(e.to_string()),
    })?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex = b.iter().fold(String::with_capacity(32), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// The schema lock, held until dropped. Closing the file releases it.
struct SchemaLock(#[expect(dead_code, reason = "held for its lock")] File);

impl SchemaLock {
    /// Waits for the lock on `<state>/.schema.lock`, creating the file if needed.
    fn take(state: &Path) -> Result<Self, MigrateError> {
        let path = state.join(SCHEMA_LOCK);
        let failed = |source| MigrateError::File {
            action: "lock",
            path: path.clone(),
            source,
        };
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(failed)?;
        loop {
            match rustix::fs::fcntl_lock(&file, rustix::fs::FlockOperation::LockExclusive) {
                Ok(()) => return Ok(Self(file)),
                Err(rustix::io::Errno::INTR) => {}
                Err(error) => return Err(failed(error.into())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_table_escapes_are_read_back() {
        assert_eq!(unescape(r"/mnt/my\040books"), "/mnt/my books");
        assert_eq!(unescape(r"/a\134b"), r"/a\b");
        assert_eq!(unescape(r"/plain\0"), r"/plain\0");
    }

    #[test]
    fn a_uuid_is_version_4_in_javas_form() {
        let id = random_uuid().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"), "{id}");
        assert!(
            id.chars()
                .all(|c| c == '-' || c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_ne!(random_uuid().unwrap(), id);
    }

    #[test]
    fn folders_are_read_as_kotlin_reads_them() {
        let read = |state: Option<&str>| {
            Folders::read(&|name| {
                (name == "WORDPERCH_STATE_DIR")
                    .then(|| state.map(str::to_owned))
                    .flatten()
            })
            .unwrap()
        };
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(read(None).state, cwd.join("data/state"));
        assert_eq!(read(None).assets, cwd.join("data/assets"));
        assert_eq!(read(Some("/srv/wp/./x/../state")).state, PathBuf::from("/srv/wp/state"));
    }

    #[test]
    fn the_state_folders_file_system_is_found() {
        let dir = tempfile::tempdir().unwrap();
        assert!(file_system(dir.path()).is_some_and(|kind| !kind.is_empty()));
    }
}
