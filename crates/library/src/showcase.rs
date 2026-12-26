use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;

pub const SLOTS: i32 = 24;
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone)]
pub struct Showcase {
    dir: PathBuf,
}

type Index = Vec<(String, i32)>;

impl Showcase {
    #[must_use]
    pub fn new(assets: &Path, connection: &str) -> Self {
        Self {
            dir: assets.join("showcase").join(connection),
        }
    }

    pub fn remember(&self, book: &str, content_type: &str, bytes: &[u8]) -> std::io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES || !content_type.starts_with("image/") {
            return Ok(());
        }
        let hash = hash(book);
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut index = self.load();
        if index.iter().any(|(h, _)| *h == hash) || index.len() >= usize::try_from(SLOTS).unwrap_or_default() {
            return Ok(());
        }
        let Some(slot) = (0..SLOTS).find(|s| index.iter().all(|(_, taken)| taken != s)) else {
            return Ok(());
        };
        std::fs::create_dir_all(&self.dir)?;
        self.write(&format!("{slot}.img"), bytes)?;
        self.write(&format!("{slot}.type"), content_type.as_bytes())?;
        self.write(&format!("{slot}.book"), book.as_bytes())?;
        index.push((hash, slot));
        self.save(index)
    }

    fn save(&self, index: Index) -> std::io::Result<()> {
        let map: serde_json::Map<String, Value> = index.into_iter().map(|(h, s)| (h, Value::from(s))).collect();
        self.write("index.json", Value::Object(map).to_string().as_bytes())
    }

    pub fn forget(assets: &Path, book: &str) -> std::io::Result<()> {
        let walls = match std::fs::read_dir(assets.join("showcase")) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            walls => walls?,
        };
        let hash = hash(book);
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for wall in walls {
            let wall = Self { dir: wall?.path() };
            let (gone, left): (Index, Index) = wall.load().into_iter().partition(|(h, _)| *h == hash);
            for (_, slot) in &gone {
                absent(&wall.dir.join(format!("{slot}.img")))?;
                absent(&wall.dir.join(format!("{slot}.type")))?;
                absent(&wall.dir.join(format!("{slot}.book")))?;
            }
            if !gone.is_empty() {
                wall.save(left)?;
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn slots(&self) -> Vec<i32> {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut slots: Vec<i32> = self.load().into_iter().map(|(_, s)| s).collect();
        slots.sort_unstable();
        slots
    }

    #[must_use]
    pub fn books(&self) -> Vec<(i32, String)> {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut books: Vec<(i32, String)> = self
            .load()
            .into_iter()
            .filter_map(|(known, slot)| {
                let book = std::fs::read_to_string(self.dir.join(format!("{slot}.book"))).ok()?;
                (hash(&book) == known).then_some((slot, book))
            })
            .collect();
        books.sort_unstable();
        books
    }

    pub fn cover(&self, slot: i32) -> Result<Option<(String, Vec<u8>)>, String> {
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
        let kind = read(&kind)?;
        let kind = wordperch_core::java::utf8::read_string(&kind)
            .map(str::to_owned)
            .map_err(|length| format!("Input length = {length}"))?;
        Ok(Some((kind, read(&image)?)))
    }

    fn load(&self) -> Index {
        let Ok(text) = std::fs::read_to_string(self.dir.join("index.json")) else {
            return Vec::new();
        };
        let Ok(map) = wordperch_core::json::from_str::<wordperch_core::json::Entries<i32>>(&text) else {
            return Vec::new();
        };
        map.0
            .into_iter()
            .filter(|(_, slot)| (0..SLOTS).contains(slot))
            .collect()
    }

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
            drop(std::fs::remove_file(&part));
            return Err(e);
        }
        drop(file);
        std::fs::rename(&part, self.dir.join(name))
    }
}

fn absent(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::{ErrorKind, Read as _};
    let reason = |e: &std::io::Error| {
        let text = e.to_string();
        text.split(" (os error").next().unwrap_or_default().to_owned()
    };
    let mut file = std::fs::File::open(path).map_err(|e| {
        if matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::NotFound) {
            path.display().to_string()
        } else {
            format!("{}: {}", path.display(), reason(&e))
        }
    })?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| reason(&e))?;
    Ok(bytes)
}

fn hash(book: &str) -> String {
    let mut hex = wordperch_crypto::tokens::to_hex(&wordperch_crypto::tokens::verifier(book));
    hex.truncate(32);
    hex
}

impl wordperch_library_api::showcase::Covers for Showcase {
    #[inline]
    fn new(assets: &Path, connection: &str) -> Self {
        Showcase::new(assets, connection)
    }

    #[inline]
    fn remember(&self, book: &str, content_type: &str, bytes: &[u8]) -> std::io::Result<()> {
        Showcase::remember(self, book, content_type, bytes)
    }

    #[inline]
    fn forget(assets: &Path, book: &str) -> std::io::Result<()> {
        Showcase::forget(assets, book)
    }

    #[inline]
    fn slots(&self) -> Vec<i32> {
        Showcase::slots(self)
    }

    #[inline]
    fn books(&self) -> Vec<(i32, String)> {
        Showcase::books(self)
    }

    #[inline]
    fn cover(&self, slot: i32) -> Result<Option<(String, Vec<u8>)>, String> {
        Showcase::cover(self, slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(n: u8) -> Vec<u8> {
        vec![0x89, 0x50, 0x4e, 0x47, n]
    }

    #[test]
    fn a_forgotten_book_leaves_every_wall_and_frees_its_place() {
        let dir = tempfile::tempdir().unwrap();
        Showcase::forget(dir.path(), "book-1").unwrap();
        let walls = ["a", "b"].map(|name| Showcase::new(dir.path(), name));
        for wall in &walls {
            wall.remember("book-1", "image/png", &png(1)).unwrap();
            wall.remember("book-2", "image/png", &png(2)).unwrap();
        }
        Showcase::forget(dir.path(), "book-1").unwrap();
        for wall in &walls {
            assert_eq!(wall.slots(), vec![1]);
            assert_eq!(wall.cover(0).unwrap(), None);
            assert!(!wall.dir.join("0.img").exists());
            assert_eq!(wall.books(), [(1, "book-2".to_owned())]);
            wall.remember("book-3", "image/png", &png(3)).unwrap();
            assert_eq!(wall.cover(0).unwrap(), Some(("image/png".to_owned(), png(3))));
        }
    }

    #[test]
    fn one_slot_per_book_and_at_most_twenty_four() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Showcase::new(dir.path(), "c");
        wall.remember("book-1", "image/png", &png(1)).unwrap();
        wall.remember("book-1", "image/png", &png(9)).unwrap();
        assert_eq!(wall.slots(), vec![0]);
        assert_eq!(wall.cover(0).unwrap(), Some(("image/png".to_owned(), png(1))));
        for n in 2..=40 {
            wall.remember(&format!("book-{n}"), "image/png", &png(n)).unwrap();
        }
        assert_eq!(wall.slots(), (0..24).collect::<Vec<_>>());
    }

    #[test]
    fn writes_the_index_compact_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Showcase::new(dir.path(), "c");
        wall.remember("a", "image/png", &png(1)).unwrap();
        wall.remember("b", "text/html", b"<script>").unwrap();
        wall.remember("b", "image/gif", &[]).unwrap();
        wall.remember("b", "image/gif", &vec![0; MAX_BYTES + 1]).unwrap();
        wall.remember("b", "image/gif", &png(2)).unwrap();
        let index = std::fs::read_to_string(dir.path().join("showcase/c/index.json")).unwrap();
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
        assert_eq!(wall.cover(5).unwrap(), Some(("image/webp".to_owned(), png(5))));
        assert_eq!(wall.cover(3).unwrap(), None);
        wall.remember("a", "image/png", &png(1)).unwrap();
        assert_eq!(wall.slots(), vec![0, 5]);
        assert_eq!(
            wall.books(),
            [(0, "a".to_owned())],
            "an older cover doesn't say its book"
        );
        for broken in ["[]", r#"{"x":1.5}"#, r#"{"x":4294967296}"#, "{", "\u{feff}{}"] {
            std::fs::write(folder.join("index.json"), broken).unwrap();
            assert_eq!(wall.slots(), Vec::<i32>::new(), "{broken}");
        }
        std::fs::write(folder.join("index.json"), r#"{"x":"5","y":1e0}"#).unwrap();
        assert_eq!(wall.slots(), vec![1, 5]);
        std::fs::write(folder.join("5.type"), b"image/\xe2\x82").unwrap();
        assert_eq!(wall.cover(5), Err("Input length = 1".to_owned()));
    }
}
