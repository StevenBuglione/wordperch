use crate::Services;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use wordperch_library_api::offline::Offline as _;

#[derive(Debug, Clone)]
pub(in crate::api) struct Dirs {
    staging: PathBuf,
}

impl Dirs {
    pub(in crate::api) fn new(staging: PathBuf) -> Self {
        Self { staging }
    }

    pub(in crate::api) fn staging(&self) -> &Path {
        &self.staging
    }

    pub(in crate::api) fn originals(&self) -> PathBuf {
        self.staging.join("originals")
    }

    pub(in crate::api) fn original<S: Services>(&self, sha: &str) -> PathBuf {
        S::LibraryOffline::original(&self.originals(), sha)
    }

    pub(in crate::api) fn pages(&self, sha: &str) -> PathBuf {
        self.staging.join("pages").join(sha)
    }

    pub(in crate::api) fn covers(&self) -> PathBuf {
        self.staging.join("covers")
    }

    pub(in crate::api) fn whole_covers(&self, sha: &str) -> PathBuf {
        self.staging.join("whole-covers").join(sha)
    }

    pub(in crate::api) fn fetched_covers(&self) -> PathBuf {
        self.staging.join("fetched-covers")
    }

    pub(in crate::api) fn audiobook_covers(&self) -> PathBuf {
        self.staging.join("audiobook-covers")
    }

    pub(in crate::api) fn sized_covers(&self) -> PathBuf {
        self.staging.join("sized-covers")
    }

    pub(in crate::api) fn extracted(&self, sha: &str) -> PathBuf {
        self.pages(sha).join("src")
    }

    pub(in crate::api) fn converted(&self, sha: &str) -> PathBuf {
        self.staging.join("converted").join(format!("{sha}.epub"))
    }
}

pub(in crate::api) fn absent(path: &Path) -> std::io::Result<()> {
    let gone = if is_file(path) {
        fs::remove_file(path)
    } else {
        fs::remove_dir_all(path)
    };
    match gone {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

pub(in crate::api) fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

pub(in crate::api) fn temp(dir: &Path, prefix: &str, suffix: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    for _ in 0..8 {
        let random = wordperch_crypto::tokens::secret_token().map_err(|e| std::io::Error::other(e.to_string()))?;
        let name = format!("{prefix}{}{suffix}", &random[..16]);
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no free temporary name"))
}

pub(in crate::api) fn sync(path: &Path) -> std::io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

pub(in crate::api) fn write_atomically(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = target.parent().ok_or_else(|| std::io::Error::other("no parent"))?;
    let part = temp(dir, "page-", ".part")?;
    let written = (|| {
        let mut file = File::create(&part)?;
        file.write_all(bytes)?;
        fs::rename(&part, target)
    })();
    drop(fs::remove_file(&part));
    written
}

pub(in crate::api) fn read(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok()
}
