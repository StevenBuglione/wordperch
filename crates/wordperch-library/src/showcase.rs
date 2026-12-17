//! The covers on the sign-in wall (Kotlin `library/Showcase.kt`): up to [`SLOTS`] covers readers have opened, kept
//! under `{assets}/showcase/{connection}` so the wall survives a restart. A slot is `{n}.img` and `{n}.type` and
//! nothing that names the book: `index.json` maps the first 32 hex digits of the SHA-256 of the book's ID to its slot,
//! only so one book never takes two slots.
//!
//! The files are the wall. Every call reads `index.json` again, as Kotlin's `Showcase` now does too, so the process
//! that writes the wall (the front door, N5-1) and the one that only reads it list and serve the same slots. Writes
//! are Kotlin's: each file goes to a `.slot-*.part` file made only for its owner, then moves into place, and the
//! index is written last, compact, in the order its entries were added.

use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;

/// How many covers the wall holds.
pub const SLOTS: i32 = 24;
/// The most one cover may weigh, in bytes.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// Kotlin's `lock`: one change to a wall at a time in this process.
static LOCK: Mutex<()> = Mutex::new(());

/// One library's wall.
#[derive(Debug, Clone)]
pub struct Showcase {
    dir: PathBuf,
}

/// The index as Kotlin's `LinkedHashMap` holds it: hash and slot, in the order they were added.
type Index = Vec<(String, i32)>;

impl Showcase {
    /// The wall of library `connection` under the assets folder (`staging/showcase/<connection>`).
    #[must_use]
    pub fn new(assets: &Path, connection: &str) -> Self {
        Self {
            dir: assets.join("showcase").join(connection),
        }
    }

    /// `remember`: keeps `book`'s cover in the first free slot, unless it isn't an image of 1 byte to 2 MiB, the book
    /// already has a slot, or the wall is full.
    ///
    /// # Errors
    /// A file couldn't be written. The caller ignores it, as Kotlin's `showOnWall` does.
    pub fn remember(&self, book: &str, content_type: &str, bytes: &[u8]) -> std::io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES || !content_type.starts_with("image/") {
            return Ok(());
        }
        let hash = hash(book);
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut index = self.load();
        if index.iter().any(|(h, _)| *h == hash) || index.len() >= SLOTS as usize {
            return Ok(());
        }
        let Some(slot) = (0..SLOTS).find(|s| index.iter().all(|(_, taken)| taken != s)) else {
            return Ok(());
        };
        std::fs::create_dir_all(&self.dir)?;
        self.write(&format!("{slot}.img"), bytes)?;
        self.write(&format!("{slot}.type"), content_type.as_bytes())?;
        index.push((hash, slot));
        let map: serde_json::Map<String, Value> = index.into_iter().map(|(h, s)| (h, Value::from(s))).collect();
        self.write("index.json", Value::Object(map).to_string().as_bytes())
    }

    /// The filled slots, in order.
    #[must_use]
    pub fn slots(&self) -> Vec<i32> {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut slots: Vec<i32> = self.load().into_iter().map(|(_, s)| s).collect();
        slots.sort_unstable();
        slots
    }

    /// The cover in `slot`: its type file's bytes and its image, or `None` when the index doesn't list the slot or
    /// either file is missing.
    ///
    /// # Errors
    /// A file the index lists couldn't be read.
    pub fn cover(&self, slot: i32) -> std::io::Result<Option<(Vec<u8>, Vec<u8>)>> {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !self.load().iter().any(|(_, s)| *s == slot) {
            return Ok(None);
        }
        let (image, kind) = (
            self.dir.join(format!("{slot}.img")),
            self.dir.join(format!("{slot}.type")),
        );
        if !image.is_file() || !kind.is_file() {
            return Ok(None);
        }
        Ok(Some((std::fs::read(kind)?, std::fs::read(image)?)))
    }

    /// `load`: the index on disk, its slots out of range left out; anything that isn't a JSON object of whole
    /// numbers that fit an `Int` (a missing file, broken JSON, text that isn't UTF-8) is an empty wall.
    fn load(&self) -> Index {
        let Ok(text) = std::fs::read_to_string(self.dir.join("index.json")) else {
            return Vec::new();
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
            return Vec::new();
        };
        let mut index = Vec::with_capacity(map.len());
        for (hash, value) in map {
            let Some(slot) = value.as_i64().and_then(|s| i32::try_from(s).ok()) else {
                return Vec::new();
            };
            if (0..SLOTS).contains(&slot) {
                index.push((hash, slot));
            }
        }
        index
    }

    /// Kotlin's `write`: a new `.slot-<n>.part` file beside `name` (owner-only, as `Files.createTempFile` makes it),
    /// then moved over `name`.
    fn write(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random).map_err(std::io::Error::other)?;
        let part = self.dir.join(format!(".slot-{}.part", u64::from_le_bytes(random)));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)?;
        if let Err(e) = file.write_all(bytes) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        drop(file);
        std::fs::rename(&part, self.dir.join(name))
    }
}

/// The first 32 hex digits of the SHA-256 of the book's ID.
fn hash(book: &str) -> String {
    let mut hex = wordperch_crypto::tokens::to_hex(&wordperch_crypto::tokens::verifier(book));
    hex.truncate(32);
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(n: u8) -> Vec<u8> {
        vec![0x89, 0x50, 0x4e, 0x47, n]
    }

    #[test]
    fn one_slot_per_book_and_at_most_twenty_four() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Showcase::new(dir.path(), "c");
        wall.remember("book-1", "image/png", &png(1)).unwrap();
        wall.remember("book-1", "image/png", &png(9)).unwrap();
        assert_eq!(wall.slots(), vec![0]);
        assert_eq!(wall.cover(0).unwrap(), Some((b"image/png".to_vec(), png(1))));
        for n in 2..=40 {
            wall.remember(&format!("book-{n}"), "image/png", &png(n)).unwrap();
        }
        assert_eq!(wall.slots(), (0..24).collect::<Vec<_>>());
    }

    #[test]
    fn writes_the_index_as_kotlin_does() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Showcase::new(dir.path(), "c");
        wall.remember("a", "image/png", &png(1)).unwrap();
        wall.remember("b", "text/html", b"<script>").unwrap();
        wall.remember("b", "image/gif", &[]).unwrap();
        wall.remember("b", "image/gif", &vec![0; MAX_BYTES + 1]).unwrap();
        wall.remember("b", "image/gif", &png(2)).unwrap();
        let index = std::fs::read_to_string(dir.path().join("showcase/c/index.json")).unwrap();
        // SHA-256("a") and SHA-256("b"), cut to 32 hex digits, in the order they were added.
        assert_eq!(
            index,
            r#"{"ca978112ca1bbdcafac231b39a23dc4d":0,"3e23e8160039594a33894f6564e1b134":1}"#
        );
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(dir.path().join("showcase/c/1.img"))
                .unwrap()
                .permissions(),
        );
        assert_eq!(mode & 0o777, 0o600);
        let names: Vec<String> = std::fs::read_dir(dir.path().join("showcase/c"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(names.iter().all(|n| !n.starts_with(".slot-")), "{names:?}");
    }

    #[test]
    fn reads_what_another_process_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Showcase::new(dir.path(), "c");
        assert_eq!(wall.slots(), Vec::<i32>::new());
        let folder = dir.path().join("showcase/c");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("index.json"), r#"{"x":3,"y":99,"x":5,"z":-1}"#).unwrap();
        std::fs::write(folder.join("5.img"), png(5)).unwrap();
        std::fs::write(folder.join("5.type"), "image/webp").unwrap();
        assert_eq!(wall.slots(), vec![5]);
        assert_eq!(wall.cover(5).unwrap(), Some((b"image/webp".to_vec(), png(5))));
        assert_eq!(wall.cover(3).unwrap(), None);
        // The next cover takes the first free slot and keeps the index's order.
        wall.remember("a", "image/png", &png(1)).unwrap();
        assert_eq!(wall.slots(), vec![0, 5]);
        for broken in ["[]", r#"{"x":1.5}"#, r#"{"x":4294967296}"#, "{", "\u{feff}{}"] {
            std::fs::write(folder.join("index.json"), broken).unwrap();
            assert_eq!(wall.slots(), Vec::<i32>::new(), "{broken}");
        }
    }
}
