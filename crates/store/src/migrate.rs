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

pub const SCHEMA_LOCK: &str = ".schema.lock";

const NETWORK_FILE_SYSTEMS: [&str; 7] = ["cifs", "smb", "smbfs", "nfs", "nfs4", "9p", "fuse.sshfs"];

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

static MIGRATING: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static MIGRATED: Condvar = Condvar::new();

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

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error("Grant the service write access to {}.", .0.display())]
    Folder(PathBuf),
    #[error("Move the active SQLite state from {} to a local filesystem.", .0.display())]
    Network(PathBuf),
    #[error(
        "Could not put back the database from before an interrupted upgrade (SQLite {code}). It is kept at {}.",
        copy.display()
    )]
    Restore { code: i32, copy: PathBuf },
    #[error("Could not copy the database before upgrading it (SQLite {code}). Check free space in {}.", state.display())]
    Copy { code: i32, state: PathBuf },
    #[error(
        "Found non-empty schema(s) \"main\" but no schema history table. Use baseline() or set baselineOnMigrate to \
         true to initialize the schema history table."
    )]
    Unrecorded,
    #[error("Migration {script} failed: {source}")]
    Migration {
        script: String,
        #[source]
        source: rusqlite::Error,
    },
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("Could not {action} {}: {source}", path.display())]
    File {
        action: &'static str,
        path: PathBuf,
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
    pub fn schema(&self) -> Option<&SchemaError> {
        match self {
            Self::Store(StoreError::Schema(error)) => Some(error),
            Self::Folder(_)
            | Self::Network(_)
            | Self::Restore { .. }
            | Self::Copy { .. }
            | Self::Unrecorded
            | Self::Migration { .. }
            | Self::Store(_)
            | Self::File { .. } => None,
        }
    }
}

#[derive(Debug)]
pub struct Migrated {
    pub version: Option<SchemaVersion>,
    pub applied: usize,
    pub restored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    pub state: PathBuf,
    pub assets: PathBuf,
}

impl Folders {
    pub fn from_env() -> io::Result<Self> {
        Self::read(&|name| std::env::var(name).ok())
    }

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

pub(crate) fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => out.push(other),
        }
    }
    out
}

pub fn migrate(state: &Path, assets: &Path) -> Result<Migrated, MigrateError> {
    Migrator::new(state, assets).run()
}

#[derive(Clone, Copy)]
pub struct Migrator<'a> {
    state: &'a Path,
    assets: &'a Path,
    migrations: &'a [Migration],
    target: Option<&'a SchemaVersion>,
    connected: Option<&'a Connected>,
}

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
    pub fn new(state: &'a Path, assets: &'a Path) -> Self {
        Self {
            state,
            assets,
            migrations: migrations(),
            target: None,
            connected: None,
        }
    }

    #[must_use]
    pub fn migrations(self, migrations: &'a [Migration]) -> Self {
        Self { migrations, ..self }
    }

    #[must_use]
    pub fn target(self, version: &'a SchemaVersion) -> Self {
        Self {
            target: Some(version),
            ..self
        }
    }

    #[must_use]
    pub fn on_connection(self, connected: &'a Connected) -> Self {
        Self {
            connected: Some(connected),
            ..self
        }
    }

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
        history::openable(&rows, self.migrations)?;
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
            if !db.is_autocommit() {
                drop(db.execute_batch("ROLLBACK"));
            }
            drop(db.pragma_update(None, "foreign_keys", true));
            drop(record(db, migration, started, false));
            Err(failed(error))
        }
    }
}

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

fn keep_copy(db: &Connection, state: &Path, partial: &Path, copy: &Path) -> Result<(), MigrateError> {
    if let Err(error) = db.backup(MAIN_DB, partial, None::<fn(Progress)>) {
        drop(fs::remove_file(partial));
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
    drop(fs::set_permissions(partial, fs::Permissions::from_mode(0o600)));
    OpenOptions::new()
        .write(true)
        .open(partial)
        .and_then(|f| f.sync_all())
        .map_err(|e| file("sync", e))?;
    fs::rename(partial, copy).map_err(|e| file("move", e))?;
    drop(File::open(state).and_then(|folder| folder.sync_all()));
    Ok(())
}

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

fn writable(path: &Path) -> Result<(), MigrateError> {
    let refused = || MigrateError::Folder(path.to_owned());
    fs::create_dir_all(path).map_err(|_| refused())?;
    if !path.is_dir() || rustix::fs::access(path, rustix::fs::Access::WRITE_OK).is_err() {
        return Err(refused());
    }
    Ok(())
}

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

fn unescape(field: &str) -> String {
    let mut rest = field.as_bytes();
    let mut out = Vec::with_capacity(rest.len());
    while let Some((&first, tail)) = rest.split_first() {
        match tail.split_at_checked(3) {
            Some((digits, after)) if first == b'\\' && digits.iter().all(|b| (b'0'..=b'7').contains(b)) => {
                out.push(digits.iter().fold(0u8, |n, d| n.wrapping_mul(8).wrapping_add(d - b'0')));
                rest = after;
            }
            _ => {
                out.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn random_uuid() -> Result<String, MigrateError> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| MigrateError::File {
        action: "read randomness for",
        path: PathBuf::from("the installation ID"),
        source: io::Error::other(e.to_string()),
    })?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let mut text = String::with_capacity(36);
    for (index, byte) in b.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            text.push('-');
        }
        let _ = write!(text, "{byte:02x}");
    }
    Ok(text)
}

pub(crate) struct SchemaLock {
    _held: File,
}

impl SchemaLock {
    pub(crate) fn take(state: &Path) -> Result<Self, MigrateError> {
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
                Ok(()) => return Ok(Self { _held: file }),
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
    fn folders_default_and_are_made_absolute() {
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
