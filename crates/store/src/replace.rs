mod admitted;
mod carry;
mod choices;
mod closed;
mod doors;
mod foreseen;
mod helpers;
mod narrowed;
mod passwords;
mod private_books;
mod returned;
mod status;
mod withdrawn;

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, MAIN_DB};

use crate::error::SchemaError;
use crate::migrate::{MigrateError, Migrator, SchemaLock};
use crate::migration::{Migration, migrations};
use crate::snapshot::{self, Manifest, SnapshotError, is_regular};
use crate::store::{DATABASE_FILE, UPGRADE_COPY};

pub use foreseen::{Foreseen, foreseen};
pub use returned::{WITHOUT_WRITES, WentBack, applied, exchange, prepare_going_back, prepare_return};
pub use status::{Effects, Phase, STATUS_FILE, Status, record, status};
pub use withdrawn::{KEY_WITHDRAWN, PASSKEY_REMOVED};

pub const STAGED: &str = "restore-next";
pub const BEFORE_RESTORE: &str = "wordperch.before-restore.sqlite3";
pub const SPACE_MARGIN: u64 = 256 * 1024 * 1024;

const READY: &str = "ready";
const REVERTING: &str = "reverting";
pub const NOT_STARTED: &str = "restore_not_started";
pub const INTERRUPTED: &str = "restore_interrupted";
const BESIDE: [&str; 3] = ["-wal", "-shm", "-journal"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Checked,
    Copied,
    Upgraded,
    Ready,
    SignInsKept,
    OneFile,
    PreviousKept,
    Swapped,
    Finished,
    Reverting,
    PutBack,
}

#[derive(Debug, thiserror::Error)]
pub enum RestoreError {
    #[error("the backup can't be used: {0}")]
    Backup(#[from] SnapshotError),
    #[error("the backup couldn't be brought up to date: {0}")]
    Upgrade(#[from] MigrateError),
    #[error("there isn't enough free space")]
    Space,
    #[error("a file couldn't be written: {0}")]
    Io(#[from] io::Error),
    #[error("the database couldn't be changed: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl RestoreError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Backup(SnapshotError::Schema(SchemaError::Newer { .. })) => "backup_newer",
            Self::Backup(SnapshotError::Io(_)) | Self::Io(_) => "restore_write_failed",
            Self::Backup(_) => "backup_damaged",
            Self::Upgrade(_) => "backup_not_upgraded",
            Self::Space => "restore_no_space",
            Self::Sqlite(_) => NOT_STARTED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Restored,
    Failed(String),
}

pub type FreeSpace = dyn Fn(&Path) -> io::Result<u64>;

#[derive(Clone, Copy)]
pub struct Restoration<'a> {
    state: &'a Path,
    assets: &'a Path,
    migrations: &'a [Migration],
    free: &'a FreeSpace,
    passed: &'a dyn Fn(Step),
}

impl std::fmt::Debug for Restoration<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Restoration")
            .field("state", &self.state)
            .field("assets", &self.assets)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    AsBackedUp,
    AsToday,
}

enum Pending {
    Nothing,
    Swapped,
    Failed(String),
}

impl<'a> Restoration<'a> {
    pub fn new(state: &'a Path, assets: &'a Path) -> Self {
        Self {
            state,
            assets,
            migrations: migrations(),
            free: &snapshot::free_space,
            passed: &|_| {},
        }
    }

    #[must_use]
    pub fn free(self, free: &'a FreeSpace) -> Self {
        Self { free, ..self }
    }

    #[must_use]
    pub fn on_step(self, passed: &'a dyn Fn(Step)) -> Self {
        Self { passed, ..self }
    }

    fn next(&self) -> PathBuf {
        self.state.join(STAGED)
    }

    fn staged(&self) -> PathBuf {
        self.next().join(DATABASE_FILE)
    }

    fn current(&self) -> PathBuf {
        self.state.join(DATABASE_FILE)
    }

    fn previous(&self) -> PathBuf {
        self.state.join(BEFORE_RESTORE)
    }

    pub fn stage(&self, source: &Path) -> Result<Manifest, RestoreError> {
        self.discard()?;
        let staged = self.unpack(source);
        if staged.is_err() {
            drop(self.discard());
        }
        staged
    }

    fn unpack(&self, source: &Path) -> Result<Manifest, RestoreError> {
        let info = snapshot::verify(source)?;
        (self.passed)(Step::Checked);
        self.check_space(&info)?;
        DirBuilder::new().mode(0o700).create(self.next())?;
        let file = self.staged();
        snapshot::copy_database(source, &info, &file)?;
        snapshot::settle_database(&file, self.migrations)?;
        snapshot::put_back_originals(source, &info, self.assets)?;
        (self.passed)(Step::Copied);
        Migrator::new(&self.next(), self.assets)
            .migrations(self.migrations)
            .run()?;
        single_file(&file)?;
        snapshot::inspect(&file)?;
        (self.passed)(Step::Upgraded);
        write_private(&self.next().join(READY), b"")?;
        sync_folder(&self.next())?;
        sync_folder(self.state)?;
        (self.passed)(Step::Ready);
        Ok(info)
    }

    fn check_space(&self, info: &Manifest) -> Result<(), RestoreError> {
        fs::create_dir_all(self.assets)?;
        let database = info.bytes.saturating_mul(3).saturating_add(SPACE_MARGIN);
        let originals = snapshot::missing_originals(info, self.assets)
            .iter()
            .fold(0_u64, |total, original| total.saturating_add(original.bytes));
        let shared = fs::metadata(self.state)?.dev() == fs::metadata(self.assets)?.dev();
        let fits = |folder: &Path, bytes: u64| (self.free)(folder).map_or(true, |free| free >= bytes);
        let enough = if shared {
            fits(self.state, database.saturating_add(originals))
        } else {
            fits(self.state, database) && (originals == 0 || fits(self.assets, originals.saturating_add(SPACE_MARGIN)))
        };
        if enough { Ok(()) } else { Err(RestoreError::Space) }
    }

    pub fn open<T>(&self, start: &dyn Fn() -> Result<T, String>) -> Result<(Outcome, T), String> {
        let said = |error: &dyn std::fmt::Display| format!("the restore could not be finished: {error}");
        match self.resume().map_err(|error| said(&error))? {
            Pending::Nothing => Ok((Outcome::Nothing, start()?)),
            Pending::Failed(why) => Ok((Outcome::Failed(why), start()?)),
            Pending::Swapped => match start() {
                Ok(started) => {
                    self.finish().map_err(|error| said(&error))?;
                    Ok((Outcome::Restored, started))
                }
                Err(why) => {
                    self.revert().map_err(|error| said(&error))?;
                    Ok((Outcome::Failed(why), start()?))
                }
            },
        }
    }

    fn resume(&self) -> Result<Pending, RestoreError> {
        if !self.state.is_dir() {
            return Ok(Pending::Nothing);
        }
        let _lock = SchemaLock::take(self.state)?;
        let reverting = self.next().join(REVERTING);
        if is_regular(&reverting) {
            self.put_back()?;
            return Ok(Pending::Failed("the restored database could not start".to_owned()));
        }
        if !is_regular(&self.next().join(READY)) {
            self.discard()?;
            let unfinished = status(self.state).is_some_and(|found| !found.phase.ended());
            if unfinished {
                self.record_end(Phase::Failed, Some(INTERRUPTED))?;
                return Ok(Pending::Failed("the server stopped while preparing it".to_owned()));
            }
            return Ok(Pending::Nothing);
        }
        if !is_regular(&self.staged()) {
            return Ok(Pending::Swapped);
        }
        match self.swap() {
            Ok(()) => Ok(Pending::Swapped),
            Err(error) => {
                self.discard()?;
                self.record_end(Phase::Failed, Some(NOT_STARTED))?;
                Ok(Pending::Failed(error.to_string()))
            }
        }
    }

    fn swap(&self) -> Result<(), RestoreError> {
        let (current, staged) = (self.current(), self.staged());
        single_file(&staged)?;
        snapshot::inspect(&staged)?;
        remove_if_present(&self.previous())?;
        self.fold_upgrade_copy()?;
        let effects = carry::today(&current, &staged, Access::AsBackedUp)?;
        self.record_effects(effects)?;
        (self.passed)(Step::SignInsKept);
        single_file(&staged)?;
        single_file(&current)?;
        fs::set_permissions(&staged, fs::metadata(&current)?.permissions())?;
        (self.passed)(Step::OneFile);
        fs::hard_link(&current, self.previous())?;
        sync_folder(self.state)?;
        (self.passed)(Step::PreviousKept);
        fs::rename(&staged, &current)?;
        drop(sync_folder(self.state));
        drop(sync_folder(&self.next()));
        (self.passed)(Step::Swapped);
        Ok(())
    }

    fn fold_upgrade_copy(&self) -> Result<(), RestoreError> {
        let copy = self.state.join(UPGRADE_COPY);
        if !copy.exists() {
            return Ok(());
        }
        let mut db = Connection::open(self.current())?;
        db.restore(MAIN_DB, &copy, None::<fn(rusqlite::backup::Progress)>)?;
        drop(db);
        single_file(&self.current())?;
        remove_if_present(&copy)?;
        Ok(())
    }

    fn finish(&self) -> Result<(), RestoreError> {
        let effects = status(self.state).and_then(|found| found.effects);
        let done = Status::new(self.backup(), Phase::Done, None);
        record(self.state, &Status { effects, ..done })?;
        (self.passed)(Step::Finished);
        self.discard()?;
        Ok(())
    }

    fn revert(&self) -> Result<(), RestoreError> {
        let _lock = SchemaLock::take(self.state)?;
        write_private(&self.next().join(REVERTING), b"")?;
        sync_folder(&self.next())?;
        (self.passed)(Step::Reverting);
        self.put_back()
    }

    fn put_back(&self) -> Result<(), RestoreError> {
        let previous = self.previous();
        if is_regular(&previous) {
            remove_if_present(&self.state.join(UPGRADE_COPY))?;
            remove_if_present(&self.state.join(format!("{UPGRADE_COPY}.partial")))?;
            for suffix in BESIDE {
                remove_if_present(&self.state.join(format!("{DATABASE_FILE}{suffix}")))?;
            }
            sync_folder(self.state)?;
            fs::rename(&previous, self.current())?;
            sync_folder(self.state)?;
        }
        (self.passed)(Step::PutBack);
        self.record_end(Phase::Failed, Some(NOT_STARTED))?;
        self.discard()?;
        Ok(())
    }

    fn backup(&self) -> String {
        status(self.state).map_or_else(String::new, |found| found.backup)
    }

    fn record_effects(&self, effects: Effects) -> io::Result<()> {
        let restarting = Status::new(self.backup(), Phase::Restarting, None);
        let effects = Some(effects);
        record(self.state, &Status { effects, ..restarting })
    }

    fn record_end(&self, phase: Phase, reason: Option<&str>) -> io::Result<()> {
        record(self.state, &Status::new(self.backup(), phase, reason))
    }

    pub fn discard(&self) -> io::Result<()> {
        let next = self.next();
        remove_if_present(&next.join(READY))?;
        if next.is_dir() {
            sync_folder(&next)?;
        }
        remove_if_present(&self.previous())?;
        match fs::remove_dir_all(&next) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

pub fn one_file(path: &Path) -> Result<(), RestoreError> {
    single_file(path)
}

fn single_file(path: &Path) -> Result<(), RestoreError> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    let mode: String = db.query_row("PRAGMA journal_mode=DELETE", [], |row| row.get(0))?;
    db.close().map_err(|(_, error)| error)?;
    let folder = path.parent().unwrap_or(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let alone = BESIDE
        .iter()
        .all(|suffix| fs::symlink_metadata(folder.join(format!("{name}{suffix}"))).is_err());
    if !mode.eq_ignore_ascii_case("delete") || !alone {
        return Err(io::Error::new(io::ErrorKind::ResourceBusy, "the database is still in use").into());
    }
    File::open(path)?.sync_all()?;
    Ok(())
}

pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
