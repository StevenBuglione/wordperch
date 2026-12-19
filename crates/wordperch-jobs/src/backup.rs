use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use wordperch_store::Store;
use wordperch_store::snapshot::{self, Manifest, STAGING_PREFIX, SnapshotError};

pub const KIND: &str = "backup";
pub const SUBJECT: &str = "server";
pub const TITLE: &str = "Back up the server";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Failed(&'static str),
    Superseded,
}

impl From<SnapshotError> for Ended {
    fn from(error: SnapshotError) -> Self {
        match error {
            SnapshotError::Io(_) => Self::Failed("backup_write_failed"),
            SnapshotError::Check(_) => Self::Failed("backup_check_failed"),
            SnapshotError::Sqlite(_) | SnapshotError::Schema(_) => Self::Failed("unexpected_error"),
            SnapshotError::Stopped => Self::Superseded,
        }
    }
}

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
        wordperch_domain::java::instant_of(SystemTime::now())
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
