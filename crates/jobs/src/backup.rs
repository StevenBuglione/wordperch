mod kept;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use wordperch_store::Store;
use wordperch_store::snapshot::{self, Manifest, STAGING_PREFIX, SnapshotError, Sources};

pub use kept::{due, list, missed_nights, next_due, remove};
pub use wordperch_jobs_api::backup::{Clock, Ended, KIND, Origin, Plan, SUBJECT, Saved, TITLE, surplus};

pub const SPACE_MARGIN: u64 = 256 * 1024 * 1024;

pub fn run(store: &Store, plan: Plan<'_>, progress: &mut dyn FnMut(i64, i64) -> bool) -> Result<Manifest, Ended> {
    run_with(store, plan, &snapshot::free_space, progress)
}

pub fn run_with(
    store: &Store,
    plan: Plan<'_>,
    free: &dyn Fn(&Path) -> io::Result<u64>,
    progress: &mut dyn FnMut(i64, i64) -> bool,
) -> Result<Manifest, Ended> {
    let Plan {
        directory,
        assets,
        origin,
        keep,
    } = plan;
    prepare(directory).map_err(|_| Ended::Failed("backup_write_failed"))?;
    let kept = list(directory);
    let earlier = kept.first().map(|saved| directory.join(&saved.name));
    let sources = Sources {
        assets: Some(assets),
        earlier: earlier.as_deref(),
    };
    let needed = snapshot::space_needed(store, sources).map_err(|error| ended(&error))?;
    if free(directory).is_ok_and(|free| free < needed.saturating_add(SPACE_MARGIN)) {
        return Err(Ended::Failed("backup_no_space"));
    }
    let target = destination(directory, own_second(&kept, now().0), origin);
    let step = &mut |done: u64, total: u64| progress(count(done), count(total));
    snapshot::write_from(store, &target, sources, step, &|| {
        wordperch_core::java::instant_of(SystemTime::now())
    })
    .map_err(|error| ended(&error))?;
    let manifest = snapshot::verify(&target).map_err(|error| ended(&error))?;
    for name in surplus(&list(directory)) {
        if keep != Some(name.as_str()) {
            drop(remove(directory, &name));
        }
    }
    let steps = 1 + u64::try_from(manifest.originals.len()).map_or(i64::MAX, count);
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

fn prepare(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    if fs::metadata(directory)?.permissions().mode() & 0o777 != 0o700 {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(STAGING_PREFIX) && entry.file_type()?.is_dir() {
            gone(fs::remove_dir_all(entry.path()))?;
        }
    }
    Ok(())
}

fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub fn own_second(kept: &[Saved], now: i64) -> i64 {
    let mut second = now;
    while kept.iter().any(|saved| saved.at == second) {
        second += 1;
    }
    second
}

pub fn destination(directory: &Path, seconds: i64, origin: Origin) -> PathBuf {
    let date = wordperch_core::java::local_date(seconds.div_euclid(86_400)).replace('-', "");
    let time = seconds.rem_euclid(86_400);
    let name = format!(
        "wordperch-{date}-{:02}{:02}{:02}{}",
        time / 3600,
        time % 3600 / 60,
        time % 60,
        kept::suffix(origin)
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

pub fn adopt(directory: &Path, folder: &Path, made_at: i64) -> io::Result<String> {
    let target = destination(directory, made_at, Origin::Manual);
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(io::ErrorKind::InvalidFilename)?
        .to_owned();
    fs::rename(folder, &target)?;
    fs::File::open(directory)?.sync_all()?;
    Ok(name)
}

fn ended(error: &SnapshotError) -> Ended {
    match error {
        SnapshotError::Io(_) => Ended::Failed("backup_write_failed"),
        SnapshotError::Check(_) => Ended::Failed("backup_check_failed"),
        SnapshotError::Sqlite(_) | SnapshotError::Schema(_) => Ended::Failed("unexpected_error"),
        SnapshotError::Stopped => Ended::Superseded,
    }
}
