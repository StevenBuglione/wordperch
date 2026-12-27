use std::fs::File;
use std::io::SeekFrom;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use wasmtime::component::Resource;
use wordperch_store::StoreError;

use super::files::{self, Trouble, Walk};
use crate::bindings::folders::wordperch::plugin::folders as wit;
use crate::imports::State;
use crate::manifest::FOLDERS;
use crate::manifest::declared::MOST_FILES_OPEN;

const PAGE: usize = 1_000;
const PART: usize = 64 << 10;
const MOST_ENDINGS: usize = 40;

#[derive(Debug, Clone)]
pub struct Listing(Arc<Mutex<Walk>>);

#[derive(Debug)]
pub struct Opened {
    file: tokio::fs::File,
    size: u64,
}

pub(super) type Told<T> = wasmtime::Result<Result<T, wit::FolderFailure>>;

const fn told(trouble: Trouble) -> wit::FolderFailure {
    match trouble {
        Trouble::Unavailable => wit::FolderFailure::Unavailable,
        Trouble::TooLarge => wit::FolderFailure::TooLarge,
    }
}

const fn problem(problem: wit::Problem) -> &'static str {
    match problem {
        wit::Problem::Unavailable => "folder_unavailable",
        wit::Problem::Empty => "folder_empty",
        wit::Problem::TooLarge => "folder_too_large",
        wit::Problem::ReaderUnavailable => "reader_unavailable",
    }
}

pub(super) async fn away<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> wasmtime::Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| wasmtime::Error::msg("The server stopped reading the folder"))
}

fn failed(error: StoreError) -> wasmtime::Error {
    wasmtime::Error::new(error).context("The server's storage failed")
}

pub(super) fn still(file: &File, stamp: &str) -> Result<(), wit::FolderFailure> {
    match files::stamp(file) {
        Some(now) if now == stamp => Ok(()),
        Some(_) => Err(wit::FolderFailure::Changed),
        None => Err(wit::FolderFailure::NotFound),
    }
}

impl State {
    pub(super) fn folder(&self, id: &str) -> Told<File> {
        self.require(FOLDERS)?;
        let services = &self.env.services;
        let found = services
            .store
            .read(|db| super::directory(db, &self.env.id, id).map_err(StoreError::from));
        let Some(directory) = found.map_err(failed)? else {
            return Ok(Err(wit::FolderFailure::NotFound));
        };
        Ok(services
            .folders
            .folder(&directory)
            .ok_or(wit::FolderFailure::Unavailable))
    }

    fn room(&self) -> Result<(), wit::FolderFailure> {
        if self.open < MOST_FILES_OPEN {
            return Ok(());
        }
        Err(wit::FolderFailure::Refused(format!(
            "A plugin has at most {MOST_FILES_OPEN} files and folders open at once."
        )))
    }
}

macro_rules! or_told {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(failure) => return Ok(Err(failure)),
        }
    };
}
pub(super) use or_told;

impl wit::Host for State {
    fn chosen(&mut self) -> wasmtime::Result<Vec<wit::Folder>> {
        self.require(FOLDERS)?;
        let store = &self.env.services.store;
        let chosen = store.read(|db| super::chosen(db, &self.env.id).map_err(StoreError::from));
        let shown = chosen.map_err(failed)?.into_iter().map(|folder| wit::Folder {
            id: folder.id,
            name: folder.directory,
            asked_at: folder.asked_at,
        });
        Ok(shown.collect())
    }

    async fn walk(&mut self, folder: String, endings: Vec<String>) -> Told<Resource<Listing>> {
        let folder = or_told!(self.folder(&folder)?);
        or_told!(self.room());
        if endings.len() > MOST_ENDINGS {
            return Ok(Err(wit::FolderFailure::Refused(format!(
                "A walk looks for at most {MOST_ENDINGS} endings."
            ))));
        }
        let walk = away(move || Walk::new(folder, endings)).await?;
        let held = self.table.push(Listing(Arc::new(Mutex::new(walk))))?;
        self.open += 1;
        Ok(Ok(held))
    }

    fn stat(&mut self, folder: String, path: String) -> Told<wit::Entry> {
        let folder = or_told!(self.folder(&folder)?);
        let found = files::open(&folder, &path).and_then(|file| files::described(&file, path));
        Ok(found.map(entry).ok_or(wit::FolderFailure::NotFound))
    }

    async fn open(&mut self, folder: String, path: String, stamp: String, offset: u64) -> Told<Resource<Opened>> {
        let folder = or_told!(self.folder(&folder)?);
        or_told!(self.room());
        let Some(file) = files::open(&folder, &path) else {
            return Ok(Err(wit::FolderFailure::NotFound));
        };
        or_told!(still(&file, &stamp));
        let size = file.metadata()?.len();
        let mut file = tokio::fs::File::from_std(file);
        file.seek(SeekFrom::Start(offset.min(size))).await?;
        let held = self.table.push(Opened { file, size })?;
        self.open += 1;
        Ok(Ok(held))
    }

    fn report(&mut self, folder: String, progress: wit::Progress) -> wasmtime::Result<()> {
        self.require(FOLDERS)?;
        let problem = progress.problem.map(problem);
        let now = (self.env.services.clock)();
        let row = rusqlite::params![
            progress.ready,
            progress.waiting,
            progress.unreadable,
            problem,
            now,
            self.env.id,
            folder
        ];
        let kept = self.env.services.store.write(|db| {
            db.execute(
                "UPDATE plugin_folder SET ready=?, waiting=?, unreadable=?, problem=?, looked_at=?
                 WHERE plugin_id=? AND id=?",
                row,
            )
            .map_err(StoreError::from)
        });
        if kept.map_err(failed)? > 0 && progress.waiting > 0 && problem.is_none() {
            self.env.unfinished.store(true, Ordering::Release);
        }
        if let Some(films) = &self.env.films {
            films.tell();
        }
        Ok(())
    }
}

fn entry(entry: files::Entry) -> wit::Entry {
    wit::Entry {
        path: entry.path,
        size: entry.size,
        stamp: entry.stamp,
    }
}

impl wit::HostListing for State {
    async fn next(&mut self, held: Resource<Listing>) -> Told<Vec<wit::Entry>> {
        let listing = self.table.get(&held)?.clone();
        let page = away(move || {
            let mut walk = listing.0.lock().unwrap_or_else(PoisonError::into_inner);
            walk.next(PAGE)
        });
        let page = page.await?;
        Ok(page.map(|page| page.into_iter().map(entry).collect()).map_err(told))
    }

    fn skipped(&mut self, held: Resource<Listing>) -> wasmtime::Result<u32> {
        let listing = self.table.get(&held)?;
        let walk = listing.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(walk.skipped())
    }

    fn drop(&mut self, held: Resource<Listing>) -> wasmtime::Result<()> {
        self.table.delete(held)?;
        self.open = self.open.saturating_sub(1);
        Ok(())
    }
}

impl wit::HostOpened for State {
    fn size(&mut self, held: Resource<Opened>) -> wasmtime::Result<u64> {
        Ok(self.table.get(&held)?.size)
    }

    async fn read(&mut self, held: Resource<Opened>) -> Told<Option<Vec<u8>>> {
        let opened = self.table.get_mut(&held)?;
        let mut part = vec![0; PART];
        let Ok(read) = opened.file.read(&mut part).await else {
            return Ok(Err(wit::FolderFailure::Unavailable));
        };
        part.truncate(read);
        Ok(Ok((read > 0).then_some(part)))
    }

    fn drop(&mut self, held: Resource<Opened>) -> wasmtime::Result<()> {
        self.table.delete(held)?;
        self.open = self.open.saturating_sub(1);
        Ok(())
    }
}
