#![expect(clippy::expect_used, reason = "a stand-in that can't keep a file fails its test")]

use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::check::hex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub size: u64,
    pub changed: String,
}

pub(super) struct Disk {
    files: PathBuf,
    uploads: PathBuf,
    begun: AtomicU32,
}

const NAME: &str = "name";

impl Disk {
    pub(super) fn new(folder: &Path) -> io::Result<Self> {
        let (files, uploads) = (folder.join("files"), folder.join("uploads"));
        fs::create_dir_all(&files)?;
        fs::create_dir_all(&uploads)?;
        Ok(Self {
            files,
            uploads,
            begun: AtomicU32::new(0),
        })
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.join(name.replace('/', "%"))
    }

    pub(super) fn keep(&self, name: &str, bytes: &[u8]) {
        fs::write(self.file(name), bytes).expect("a kept file");
    }

    pub(super) fn remove(&self, name: &str) {
        drop(fs::remove_file(self.file(name)));
    }

    pub(super) fn read(&self, name: &str, from: u64, length: u64) -> Option<Vec<u8>> {
        let mut file = File::open(self.file(name)).ok()?;
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        file.take(length).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    pub(super) fn files(&self, prefix: &str) -> Vec<Kept> {
        let mut found: Vec<Kept> = fs::read_dir(&self.files)
            .expect("the files")
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().to_str()?.replace('%', "/");
                Some(Kept {
                    name,
                    size: entry.metadata().ok()?.len(),
                    changed: "2026-12-23T10:11:12.000Z".to_owned(),
                })
            })
            .filter(|file| file.name.starts_with(prefix))
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }

    pub(super) fn begin(&self, name: &str) -> String {
        let id = format!("upload-{}", self.begun.fetch_add(1, Ordering::Relaxed));
        let folder = self.uploads.join(&id);
        fs::create_dir_all(&folder).expect("an upload");
        fs::write(folder.join(NAME), name).expect("its name");
        id
    }

    fn upload(&self, id: &str) -> Option<PathBuf> {
        let folder = self.uploads.join(id);
        (!id.is_empty() && !id.contains(['/', '.']) && folder.is_dir()).then_some(folder)
    }

    pub(super) fn add(&self, id: &str, part: &str, bytes: &[u8]) -> bool {
        let Some(folder) = self.upload(id) else { return false };
        fs::write(folder.join(format!("part-{part}")), bytes).expect("a part");
        fs::write(folder.join(format!("tag-{part}")), hex(bytes)).expect("its tag");
        true
    }

    pub(super) fn give_up(&self, id: &str) -> bool {
        self.upload(id).is_some_and(|folder| fs::remove_dir_all(folder).is_ok())
    }

    pub(super) fn uploads(&self, prefix: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = fs::read_dir(&self.uploads)
            .expect("the uploads")
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = fs::read_to_string(entry.path().join(NAME)).ok()?;
                Some((name, entry.file_name().into_string().ok()?))
            })
            .filter(|(name, _)| name.starts_with(prefix))
            .collect();
        found.sort();
        found
    }

    pub(super) fn finish(&self, id: &str, parts: &[(String, String)]) -> Result<(), &'static str> {
        let folder = self.upload(id).ok_or("NoSuchUpload")?;
        let name = fs::read_to_string(folder.join(NAME)).map_err(|_| "NoSuchUpload")?;
        let whole = folder.join("whole");
        let mut out = File::create(&whole).expect("the whole file");
        for (number, tag) in parts {
            if fs::read_to_string(folder.join(format!("tag-{number}"))).ok().as_ref() != Some(tag) {
                return Err("InvalidPart");
            }
            let mut part = File::open(folder.join(format!("part-{number}"))).map_err(|_| "InvalidPart")?;
            io::copy(&mut part, &mut out).expect("a joined part");
        }
        fs::rename(&whole, self.file(&name)).expect("a finished file");
        drop(fs::remove_dir_all(folder));
        Ok(())
    }
}
