use std::cell::Cell;
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_audiobooks::Audiobooks;
use wordperch_audiobooks_api::{
    Asked, Audiobook, Audiobooks as _, Corrected, Correction, Edit, Guard, Listed, NewPlace, Page, Report, Saved, Told,
};
use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::Recording;
use wordperch_core::reading::checkpoint::Reading;
use wordperch_folders_api::audio::{Audio, AudioFile};
use wordperch_folders_api::{Files, Job};
use wordperch_store::{Result, Sqlite, Store, migrations};

pub(crate) const PAGE: Page = Page { offset: 0, limit: 50 };

pub(crate) struct Disk;

fn stamp(file: &File) -> String {
    let meta = file.metadata().unwrap();
    format!("{}:{}:{}", meta.ino(), meta.len(), meta.mtime_nsec())
}

fn walk(folder: &Path, prefix: &str, found: &mut Vec<AudioFile>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.path().is_dir() {
            walk(&entry.path(), &format!("{path}/"), found);
        } else {
            let stamp = stamp(&File::open(entry.path()).unwrap());
            found.push(AudioFile { path, stamp });
        }
    }
}

fn place_of(folder: &File) -> PathBuf {
    use std::os::fd::AsRawFd as _;
    fs::read_link(format!("/proc/self/fd/{}", folder.as_raw_fd())).unwrap()
}

impl Audio<Sqlite> for Disk {
    fn audio_folder(_: &Connection, job: Job<'_>) -> Result<File> {
        Ok(File::open(job.root.join(job.connection)).unwrap())
    }

    fn audio_files(folder: &File) -> Result<Vec<AudioFile>> {
        let mut found = Vec::new();
        walk(&place_of(folder), "", &mut found);
        found.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(found)
    }

    fn audio_file(folder: &File, path: &str) -> Result<(File, String)> {
        let file = File::open(place_of(folder).join(path)).unwrap();
        let stamp = stamp(&file);
        Ok((file, stamp))
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands in for a helper that may answer nothing"
)]
pub(crate) fn read(files: Vec<PathBuf>) -> Told {
    let told = |path: PathBuf| {
        let text = fs::read_to_string(path).unwrap();
        serde_json::from_str::<Recording>(&text).ok()
    };
    Some(files.into_iter().map(told).collect())
}

pub(crate) struct Home {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) store: Store,
    pub(crate) reading: Cell<Reading>,
}

impl Home {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let db = Connection::open(&path).unwrap();
        for migration in migrations() {
            db.execute_batch(migration.sql).unwrap();
        }
        for (name, position) in [("books", 1), ("others", 2)] {
            fs::create_dir(dir.path().join(name)).unwrap();
            db.execute_batch(&format!(
                "INSERT INTO library_connection(id,base_url) VALUES('{name}','folder:{name}');
                 INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
                    VALUES('{name}','{name}','{name}','folder',{position},X'',0);
                 INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('{name}','{name}',0,'1');
                 INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                    VALUES('reader-{position}','{name}',{position},'Bea',X'',1);"
            ))
            .unwrap();
        }
        drop(db);
        Self {
            store: Store::open(path).unwrap(),
            dir,
            reading: Cell::default(),
        }
    }

    pub(crate) fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join("books").join(path)
    }

    pub(crate) fn put(&self, path: &str, told: &Recording) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, serde_json::to_vec(told).unwrap()).unwrap();
    }

    pub(crate) fn scan_with(&self, read: impl Fn(Vec<PathBuf>) -> Told, budget: usize) -> Report {
        self.scan_at(100, read, budget)
    }

    pub(crate) fn scan_at(&self, now: i64, read: impl Fn(Vec<PathBuf>) -> Told, budget: usize) -> Report {
        let files = Files {
            root: self.dir.path().to_owned(),
            originals: self.dir.path().to_owned(),
        };
        Audiobooks::scan::<Disk>(&self.store, files.job("books"), read, budget, now).unwrap()
    }

    pub(crate) fn scan(&self) -> Report {
        self.scan_with(read, 100)
    }

    pub(crate) fn listed(&self) -> Vec<Listed> {
        self.listed_in(&["books"])
    }

    pub(crate) fn listed_in(&self, libraries: &[&str]) -> Vec<Listed> {
        let libraries: Vec<String> = libraries.iter().map(|name| (*name).to_owned()).collect();
        let found = self
            .store
            .read(|db| Audiobooks::list(db, asked(&libraries), PAGE))
            .unwrap();
        assert_eq!(usize::try_from(found.1).unwrap(), found.0.len());
        found.0
    }

    pub(crate) fn only(&self) -> Audiobook {
        let listed = self.listed();
        assert_eq!(listed.len(), 1);
        let books = ["books".to_owned()];
        self.store
            .read(|db| Audiobooks::audiobook(db, asked(&books), &listed.first().unwrap().id))
            .unwrap()
            .unwrap()
    }

    pub(crate) fn save(&self, book: &Audiobook, part: u32, at_ms: i64, guard: Guard<'_>) -> Saved {
        let place = NewPlace {
            version: &book.version,
            part,
            at_ms,
            device: Some("Kitchen phone"),
            guard,
            reading: self.reading.get(),
        };
        let books = ["books".to_owned()];
        self.store
            .write(|tx| Audiobooks::save(tx, asked(&books), &book.listed.id, place, 200))
            .unwrap()
    }

    pub(crate) fn correct(&self, revision: u32, correction: Correction<'_>) -> Corrected {
        let book = self.only();
        let edit = Edit {
            version: &book.version,
            revision,
            correction,
        };
        self.store
            .write(|tx| Audiobooks::correct(tx, &book.listed.id, edit, 200))
            .unwrap()
    }

    pub(crate) fn shown(&self) -> Vec<(String, u32, i64, Option<i64>)> {
        let told = |chapter: wordperch_audiobooks_api::Chapter| {
            (
                chapter.title.unwrap_or_default(),
                chapter.part,
                chapter.start_ms,
                chapter.end_ms,
            )
        };
        self.only().chapters.into_iter().map(told).collect()
    }
}

pub(crate) fn asked(libraries: &[String]) -> Asked<'_> {
    Asked {
        reader: "reader-1",
        libraries,
    }
}

pub(crate) fn chapter(number: u32) -> Recording {
    Recording {
        format: Some(AudioFormat::Mp3),
        length_ms: Some(60_000),
        album: Some("The Tide".to_owned()),
        title: Some(format!("Chapter {number}")),
        number: Some(number),
        author: Some("A. Writer".to_owned()),
        ..Recording::default()
    }
}

pub(crate) fn first(operation: &str) -> Guard<'_> {
    Guard::Revision { expected: 0, operation }
}
