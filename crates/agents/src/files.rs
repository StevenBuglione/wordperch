use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use wordperch_artifacts::checksum::Hasher;

use crate::Error;

pub(crate) fn random_name(prefix: &str) -> String {
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    format!("{prefix}{}", crate::hex(&bytes))
}

pub(crate) fn replace(file: &Path, bytes: &[u8]) -> Result<(), Error> {
    let refused = |e: std::io::Error| Error::refused(e.to_string());
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(refused)?;
    let temporary = folder.join(random_name(".agents"));
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(refused)?;
    let written = out
        .write_all(bytes)
        .and_then(|()| out.sync_all())
        .and_then(|()| std::fs::rename(&temporary, file));
    if written.is_err() {
        drop(std::fs::remove_file(&temporary));
    }
    written.map_err(refused)
}

pub(crate) fn create(file: &Path, bytes: &[u8]) -> Result<(), Error> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let whole = folder.join(random_name(".agents"));
    replace(&whole, bytes)?;
    let placed = std::fs::hard_link(&whole, file);
    drop(std::fs::remove_file(&whole));
    match placed {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => Err(Error::refused(error.to_string())),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
    length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

#[derive(Debug, Default)]
pub(crate) struct Digests(Mutex<HashMap<(PathBuf, usize), (Stamp, String)>>);

impl Digests {
    pub(crate) fn matches(&self, path: &Path, published: &str) -> bool {
        self.of(path, published).is_ok_and(|digest| digest == published)
    }

    pub(crate) fn of(&self, path: &Path, published: &str) -> std::io::Result<String> {
        let real = std::fs::canonicalize(path)?;
        let mut file = std::fs::File::open(&real)?;
        let stamp = stamp(&file)?;
        let key = (real, published.len());
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        if let Some((seen, digest)) = known
            && seen == stamp
        {
            return Ok(digest);
        }
        let mut hash = Hasher::like(published);
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(buffer.get(..count).unwrap_or_default());
        }
        let digest = hash.finish();
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, (stamp, digest.clone()));
        Ok(digest)
    }
}

fn stamp(file: &std::fs::File) -> std::io::Result<Stamp> {
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok(Stamp {
        device: meta.dev(),
        inode: meta.ino(),
        length: meta.len(),
        modified: (meta.mtime(), meta.mtime_nsec()),
        changed: (meta.ctime(), meta.ctime_nsec()),
    })
}
