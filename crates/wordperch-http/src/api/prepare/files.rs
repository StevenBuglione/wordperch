//! Where preparing keeps its files under the installation's assets directory (Kotlin's `staging`): the originals as
//! `originals/<digest>.epub` whatever their format, a PDF's layout, words and drawn pages under `pages/<digest>/`,
//! and the EPUB made from a KEPUB or FB2 under `converted/`. Everything but the originals can be made again.

use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The installation's directories for prepared books.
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

    /// The original with digest `sha`.
    pub(in crate::api) fn original(&self, sha: &str) -> PathBuf {
        wordperch_library::offline::original(&self.originals(), sha)
    }

    /// A book's drawn pages, layout and words (`pageCache`).
    pub(in crate::api) fn pages(&self, sha: &str) -> PathBuf {
        self.staging.join("pages").join(sha)
    }

    /// Where a 7z or RAR comic's pages are kept, unpacked once (`pageCache(digest).resolve("src")`).
    pub(in crate::api) fn extracted(&self, sha: &str) -> PathBuf {
        self.pages(sha).join("src")
    }

    /// The EPUB made from a KEPUB or FB2 original (`convertedCopy`).
    pub(in crate::api) fn converted(&self, sha: &str) -> PathBuf {
        self.staging.join("converted").join(format!("{sha}.epub"))
    }
}

/// A regular file, not followed through a link (`isRegularFile(NOFOLLOW_LINKS)`).
pub(in crate::api) fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

/// A new, empty file `{prefix}{random}{suffix}` in `dir` that nothing else uses (`Files.createTempFile`).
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

/// Forces `path`'s bytes to disk (`FileChannel.force(true)`).
pub(in crate::api) fn sync(path: &Path) -> std::io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

/// Writes `bytes` to `target` through a temporary file beside it and an atomic rename (`writeAtomically`).
pub(in crate::api) fn write_atomically(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = target.parent().ok_or_else(|| std::io::Error::other("no parent"))?;
    let part = temp(dir, "page-", ".part")?;
    let written = (|| {
        let mut file = File::create(&part)?;
        file.write_all(bytes)?;
        fs::rename(&part, target)
    })();
    let _ = fs::remove_file(&part);
    written
}

/// The bytes of `path`, or `None` when it can't be read.
pub(in crate::api) fn read(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok()
}
