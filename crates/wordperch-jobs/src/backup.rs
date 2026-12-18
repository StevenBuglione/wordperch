//! The `backup` job (Kotlin `ops/BackupJob.kt`): the verified snapshot `backup create-with-originals` writes, in a
//! new folder of the backup directory named for when it started. It can't pause, since SQLite copies the database in
//! one go, but it stops between steps once cancelled. A stopped or interrupted backup leaves only its hidden staging
//! folder, which the next backup clears first.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use wordperch_store::Store;
use wordperch_store::snapshot::{self, Manifest, STAGING_PREFIX, SnapshotError};

/// The kind's ID, stored in each row.
pub const KIND: &str = "backup";
/// Every backup job has this subject: one waits or runs at a time.
pub const SUBJECT: &str = "server";
/// Its title in Admin → Jobs.
pub const TITLE: &str = "Back up the server";

/// Why a backup ended without finishing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// Failed for this reason (`JobFailure`).
    Failed(&'static str),
    /// The run was paused, cancelled or replaced: its token is gone.
    Superseded,
}

impl From<SnapshotError> for Ended {
    fn from(error: SnapshotError) -> Self {
        match error {
            SnapshotError::Io(_) => Self::Failed("backup_write_failed"),
            SnapshotError::Check(_) => Self::Failed("backup_check_failed"),
            // Kotlin's `SQLException` is neither: the queue records it as unexpected. A backup never refuses a schema.
            SnapshotError::Sqlite(_) | SnapshotError::Schema(_) => Self::Failed("unexpected_error"),
            SnapshotError::Stopped => Self::Superseded,
        }
    }
}

/// Runs one backup into `directory`, with the originals from `assets`. `progress(done, total)` records each step and
/// returns false once this run was superseded, which stops it. Blocking: run it on a blocking thread.
pub fn run(
    store: &Store,
    directory: &Path,
    assets: &Path,
    progress: &mut dyn FnMut(i64, i64) -> bool,
) -> Result<Manifest, Ended> {
    prepare(directory).map_err(|_| Ended::Failed("backup_write_failed"))?;
    let target = destination(directory, now().0);
    let step = &mut |done: u64, total: u64| progress(count(done), count(total));
    snapshot::write(store, &target, Some(assets), step, &|| {
        let (seconds, nanos) = now();
        // The JVM's clock counts microseconds.
        wordperch_domain::java::instant_at(seconds, nanos / 1_000 * 1_000)
    })?;
    let manifest = snapshot::verify(&target)?;
    let steps = 1 + count(manifest.originals.len() as u64);
    if progress(steps, steps) {
        Ok(manifest)
    } else {
        Err(Ended::Superseded)
    }
}

fn count(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn now() -> (i64, u32) {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (i64::try_from(at.as_secs()).unwrap_or(i64::MAX), at.subsec_nanos())
}

/// The backup directory, made owner-only, without what a dead process left half-written: only hidden staging
/// folders, which go first.
fn prepare(directory: &Path) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    if fs::metadata(directory)?.permissions().mode() & 0o777 != 0o700 {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(STAGING_PREFIX) && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

/// A new folder for this backup, `wordperch-yyyyMMdd-HHmmss` in UTC, with `-2`, `-3`… when that is taken.
pub fn destination(directory: &Path, seconds: i64) -> PathBuf {
    let date = wordperch_domain::java::local_date(seconds.div_euclid(86_400)).replace('-', "");
    let time = seconds.rem_euclid(86_400);
    let name = format!(
        "wordperch-{date}-{:02}{:02}{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60
    );
    let mut n = 1u32;
    loop {
        let path = if n == 1 {
            directory.join(&name)
        } else {
            directory.join(format!("{name}-{n}"))
        };
        if fs::symlink_metadata(&path).is_err() {
            return path;
        }
        n += 1;
    }
}
