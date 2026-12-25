use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::sync::{OwnedMutexGuard, Semaphore};
use wordperch_content::blocks::hex;
use wordperch_content::picture::{SIZED_AS, Sizes};

use super::files::{Dirs, absent, read, write_atomically};
use super::lock;

const LIMIT: u64 = 512 << 20;
const SWEEP_AFTER: u64 = 16 << 20;
const UNUSED: Duration = Duration::from_hours(24 * 60);
const TOUCHED_AGAIN: Duration = Duration::from_hours(24);
const REFRESHED_AT_ONCE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Size {
    Small,
    Medium,
}

impl Size {
    pub(in crate::api) const fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::api) struct Note {
    pub(in crate::api) key: String,
    pub(in crate::api) edition: Option<String>,
    pub(in crate::api) changed: Option<String>,
    pub(in crate::api) at: i64,
}

pub(in crate::api) fn key(kind: &str, of: &[u8]) -> String {
    let digest = Sha256::new()
        .chain_update(SIZED_AS)
        .chain_update([0])
        .chain_update(kind)
        .chain_update([0])
        .chain_update(of)
        .finalize();
    short(&digest)
}

fn short(digest: &[u8]) -> String {
    hex(digest.get(..16).unwrap_or_default())
}

#[derive(Debug)]
pub(in crate::api) struct Sized {
    dir: PathBuf,
    forgotten: Mutex<u64>,
    making: Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>,
    unswept: AtomicU64,
    pub(in crate::api) refreshing: Semaphore,
}

impl Sized {
    pub(super) fn new(dirs: &Dirs) -> Self {
        Self {
            dir: dirs.sized_covers(),
            forgotten: Mutex::default(),
            making: Mutex::default(),
            unswept: AtomicU64::new(SWEEP_AFTER),
            refreshing: Semaphore::new(REFRESHED_AT_ONCE),
        }
    }

    fn folder(&self, book: &str) -> PathBuf {
        self.dir.join(short(&Sha256::digest(book)))
    }

    fn note_file(&self, book: &str, copy: &str) -> PathBuf {
        self.folder(book).join(format!("{}.json", short(&Sha256::digest(copy))))
    }

    fn picture_file(&self, book: &str, key: &str, size: Size) -> PathBuf {
        self.folder(book).join(format!("{key}.{}", size.name()))
    }

    pub(in crate::api) fn note(&self, book: &str, copy: &str) -> Option<Note> {
        serde_json::from_slice(&read(&self.note_file(book, copy))?).ok()
    }

    pub(in crate::api) fn picture(&self, book: &str, key: &str, size: Size) -> Option<Vec<u8>> {
        let file = self.picture_file(book, key, size);
        let bytes = read(&file)?;
        used(&file);
        Some(bytes)
    }

    pub(in crate::api) fn forgotten(&self) -> u64 {
        *lock(&self.forgotten)
    }

    fn unless_forgotten(&self, since: u64, write: impl FnOnce() -> std::io::Result<()>) {
        let forgotten = lock(&self.forgotten);
        if *forgotten != since {
            return;
        }
        if let Err(error) = write() {
            tracing::warn!(%error, "A cover's sizes could not be kept");
        }
    }

    pub(in crate::api) fn keep(&self, book: &str, key: &str, sizes: &Sizes, since: u64) {
        self.unless_forgotten(since, || {
            std::fs::create_dir_all(self.folder(book))?;
            write_atomically(&self.picture_file(book, key, Size::Small), &sizes.small)?;
            write_atomically(&self.picture_file(book, key, Size::Medium), &sizes.medium)
        });
        let written = u64::try_from(sizes.small.len() + sizes.medium.len()).unwrap_or(u64::MAX);
        if self.unswept.fetch_add(written, Ordering::Relaxed) >= SWEEP_AFTER {
            self.unswept.store(0, Ordering::Relaxed);
            sweep(&self.dir, LIMIT, SystemTime::now());
        }
    }

    pub(in crate::api) fn keep_note(&self, book: &str, copy: &str, note: &Note, since: u64) {
        self.unless_forgotten(since, || {
            std::fs::create_dir_all(self.folder(book))?;
            write_atomically(&self.note_file(book, copy), &serde_json::to_vec(note)?)
        });
    }

    pub(in crate::api) fn drop_note(&self, book: &str, copy: &str) {
        drop(std::fs::remove_file(self.note_file(book, copy)));
    }

    pub(in crate::api) fn forget(&self, book: &str) -> std::io::Result<()> {
        let mut forgotten = lock(&self.forgotten);
        *forgotten += 1;
        absent(&self.folder(book))
    }

    fn turn(&self, copy: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut making = lock(&self.making);
        if let Some(turn) = making.get(copy).and_then(Weak::upgrade) {
            return turn;
        }
        making.retain(|_, turn| turn.strong_count() > 0);
        let turn = Arc::new(tokio::sync::Mutex::new(()));
        making.insert(copy.to_owned(), Arc::downgrade(&turn));
        turn
    }

    pub(in crate::api) async fn alone(&self, copy: &str) -> OwnedMutexGuard<()> {
        self.turn(copy).lock_owned().await
    }

    pub(in crate::api) fn alone_now(&self, copy: &str) -> Option<OwnedMutexGuard<()>> {
        self.turn(copy).try_lock_owned().ok()
    }
}

fn used(file: &Path) {
    let now = SystemTime::now();
    let lately = std::fs::metadata(file)
        .and_then(|kept| kept.modified())
        .is_ok_and(|at| now.duration_since(at).is_ok_and(|ago| ago < TOUCHED_AGAIN));
    if !lately {
        drop(std::fs::File::open(file).and_then(|kept| kept.set_modified(now)));
    }
}

struct Old {
    at: SystemTime,
    bytes: u64,
    file: PathBuf,
}

fn everything(dir: &Path) -> std::io::Result<Vec<Old>> {
    let mut all = Vec::new();
    for folder in std::fs::read_dir(dir)? {
        let Ok(files) = std::fs::read_dir(folder?.path()) else {
            continue;
        };
        for file in files.flatten() {
            let Ok(about) = file.metadata() else { continue };
            all.push(Old {
                at: about.modified()?,
                bytes: about.len(),
                file: file.path(),
            });
        }
    }
    Ok(all)
}

fn sweep(dir: &Path, limit: u64, now: SystemTime) {
    let mut kept = match everything(dir) {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, "The kept cover sizes could not be tidied");
            return;
        }
    };
    kept.sort_by_key(|old| old.at);
    let mut total: u64 = kept.iter().map(|old| old.bytes).sum();
    for old in kept {
        let unused = now.duration_since(old.at).is_ok_and(|ago| ago > UNUSED);
        if total <= limit && !unused {
            break;
        }
        if std::fs::remove_file(&old.file).is_ok() {
            total -= old.bytes;
        }
        if let Some(folder) = old.file.parent() {
            drop(std::fs::remove_dir(folder));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> Sizes {
        Sizes {
            small: vec![1; 10],
            medium: vec![2; 90],
        }
    }

    #[test]
    fn the_oldest_covers_leave_first_and_the_unused_ones_in_any_case() {
        let folder = tempfile::tempdir().unwrap();
        let sized = Sized::new(&Dirs::new(folder.path().to_owned()));
        let now = SystemTime::now();
        for (book, days) in [("old", 5), ("new", 1), ("unused", 61)] {
            sized.keep(book, "k", &sizes(), 0);
            for size in [Size::Small, Size::Medium] {
                let file = std::fs::File::open(sized.picture_file(book, "k", size)).unwrap();
                file.set_modified(now - Duration::from_hours(24 * days)).unwrap();
            }
        }
        let there = || ["old", "new", "unused"].map(|book| sized.picture_file(book, "k", Size::Medium).is_file());
        sweep(&sized.dir, 1000, now);
        assert_eq!(there(), [true, true, false]);
        assert!(!sized.folder("unused").exists());
        sweep(&sized.dir, 100, now);
        assert_eq!(there(), [false, true, false]);
        assert!(sized.picture("new", "k", Size::Small).is_some());
        let file = sized.picture_file("new", "k", Size::Small);
        let used = std::fs::metadata(file).unwrap().modified().unwrap();
        assert!(now.duration_since(used).unwrap_or_default() < Duration::from_mins(1));
    }

    #[test]
    fn what_was_forgotten_meanwhile_is_not_kept() {
        let folder = tempfile::tempdir().unwrap();
        let sized = Sized::new(&Dirs::new(folder.path().to_owned()));
        let since = sized.forgotten();
        sized.keep("book", "k", &sizes(), since);
        assert_eq!(sized.picture("book", "k", Size::Medium), Some(vec![2; 90]));
        sized.forget("book").unwrap();
        assert_eq!(sized.picture("book", "k", Size::Medium), None);
        sized.keep("book", "k", &sizes(), since);
        assert_eq!(sized.picture("book", "k", Size::Medium), None);
        sized.keep("book", "k", &sizes(), sized.forgotten());
        assert!(sized.picture("book", "k", Size::Medium).is_some());
    }
}
