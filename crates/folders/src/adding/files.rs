use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rustix::fs::OFlags;
use wordperch_folders_api::adding::Places;
use wordperch_store::{Error, Result};

const LOST: Error = Error::Internal("the files of added books could not be reached");
pub(super) const NO_SPACE: Error = Error::Failure("no_space");

static WRITING: Mutex<()> = Mutex::new(());

pub(super) fn partial(places: &Places, id: &str) -> PathBuf {
    places.adding.join(id)
}

pub(super) fn original(places: &Places, digest: &str) -> PathBuf {
    kept(&places.originals, digest)
}

pub(super) fn kept(originals: &Path, digest: &str) -> PathBuf {
    originals.join(format!("{digest}.epub"))
}

pub(super) fn received(places: &Places, id: &str) -> u64 {
    fs::symlink_metadata(partial(places, id))
        .ok()
        .filter(fs::Metadata::is_file)
        .map_or(0, |found| found.len())
}

pub(super) fn open(path: &Path) -> Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let flags = i32::try_from((OFlags::NOFOLLOW | OFlags::CLOEXEC).bits()).map_err(|_| LOST)?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags)
        .open(path)
        .map_err(|_| LOST)?;
    if file.metadata().map_err(|_| LOST)?.is_file() {
        Ok(file)
    } else {
        Err(LOST)
    }
}

fn failed(error: &std::io::Error) -> Error {
    if matches!(error.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) {
        NO_SPACE
    } else {
        LOST
    }
}

pub(super) fn append(places: &Places, id: &str, from: u64, bytes: &[u8]) -> Result<()> {
    let _one = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if received(places, id) != from {
        return Err(Error::Failure("upload_moved"));
    }
    fs::create_dir_all(&places.adding).map_err(|e| failed(&e))?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(partial(places, id))
        .map_err(|e| failed(&e))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    written.map_err(|error| {
        drop(file.set_len(from));
        failed(&error)
    })
}

pub(super) fn keep(places: &Places, id: &str, digest: &str) -> Result<()> {
    fs::create_dir_all(&places.originals).map_err(|e| failed(&e))?;
    let (from, to) = (partial(places, id), original(places, digest));
    match fs::hard_link(&from, &to) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => fs::rename(&from, &to).map_err(|e| failed(&e))?,
        Ok(()) | Err(_) => {}
    }
    File::open(&places.originals)
        .and_then(|folder| folder.sync_all())
        .map_err(|e| failed(&e))
}

pub(super) fn discard(places: &Places, id: &str) {
    drop(fs::remove_file(partial(places, id)));
}

pub(super) fn free(folder: &Path) -> Result<u64> {
    let there = folder.ancestors().find(|path| path.is_dir()).ok_or(LOST)?;
    let found = rustix::fs::statvfs(there).map_err(|_| LOST)?;
    Ok(found.f_bavail.saturating_mul(found.f_frsize))
}
