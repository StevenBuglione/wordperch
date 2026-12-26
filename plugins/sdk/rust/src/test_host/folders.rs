use std::collections::BTreeMap;
use std::rc::Rc;

use super::imports::granted;
use super::{State, current};
use crate::audio_files::{AudioFile, MOST_AT_ONCE, Tags};
use crate::folders::{Entry, Folder, FolderFailure, Progress};
use crate::manifest::FOLDERS;
use crate::manifest::declared::MOST_FILES_OPEN;

const PAGE: usize = 1_000;
const PART: usize = 64 * 1024;

#[derive(Clone, Debug)]
struct File {
    stamp: String,
    bytes: Vec<u8>,
    tags: Option<Tags>,
    cover: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct TestFolder {
    folder: Folder,
    files: BTreeMap<String, File>,
    failure: Option<FolderFailure>,
}

impl TestFolder {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            folder: Folder {
                id: id.to_owned(),
                name: name.to_owned(),
                asked_at: 0,
            },
            files: BTreeMap::new(),
            failure: None,
        }
    }

    #[must_use]
    pub fn asked_at(mut self, seconds: i64) -> Self {
        self.folder.asked_at = seconds;
        self
    }

    #[must_use]
    pub fn with_file(mut self, path: &str, stamp: &str, bytes: &[u8]) -> Self {
        let file = File {
            stamp: stamp.to_owned(),
            bytes: bytes.to_vec(),
            tags: None,
            cover: None,
        };
        self.files.insert(path.to_owned(), file);
        self
    }

    #[must_use]
    pub fn with_song(self, path: &str, stamp: &str, bytes: &[u8], tags: Tags) -> Self {
        let mut folder = self.with_file(path, stamp, bytes);
        if let Some(file) = folder.files.get_mut(path) {
            file.tags = Some(tags);
        }
        folder
    }

    #[must_use]
    pub fn with_cover(mut self, path: &str, picture: &[u8]) -> Self {
        if let Some(file) = self.files.get_mut(path) {
            file.cover = Some(picture.to_vec());
        }
        self
    }

    #[must_use]
    pub fn without_file(mut self, path: &str) -> Self {
        self.files.remove(path);
        self
    }

    #[must_use]
    pub fn failing(mut self, failure: FolderFailure) -> Self {
        self.failure = Some(failure);
        self
    }

    pub(super) fn id(&self) -> &str {
        &self.folder.id
    }

    pub(super) fn holds(&self, path: &str, stamp: &str) -> bool {
        self.with_stamp(path, stamp).is_ok()
    }

    fn file(&self, path: &str) -> Result<&File, FolderFailure> {
        self.files.get(path).ok_or(FolderFailure::NotFound)
    }

    fn with_stamp(&self, path: &str, stamp: &str) -> Result<&File, FolderFailure> {
        let file = self.file(path)?;
        if file.stamp == stamp {
            Ok(file)
        } else {
            Err(FolderFailure::Changed)
        }
    }
}

fn entry(path: &str, file: &File) -> Entry {
    Entry {
        path: path.to_owned(),
        size: u64::try_from(file.bytes.len()).unwrap_or(u64::MAX),
        stamp: file.stamp.clone(),
    }
}

fn of<'a>(state: &'a State, id: &str) -> Result<&'a TestFolder, FolderFailure> {
    granted(state, FOLDERS, "folders");
    let found = state.folders.iter().find(|folder| folder.id() == id);
    let folder = found.ok_or(FolderFailure::NotFound)?;
    folder.failure.clone().map_or(Ok(folder), Err)
}

fn room(state: &State) -> Result<Rc<()>, FolderFailure> {
    if Rc::strong_count(&state.open) <= MOST_FILES_OPEN {
        return Ok(Rc::clone(&state.open));
    }
    Err(FolderFailure::Refused(format!(
        "A plugin has at most {MOST_FILES_OPEN} files and folders open at once."
    )))
}

#[derive(Debug)]
pub(crate) struct Listing {
    entries: std::vec::IntoIter<Entry>,
    _open: Rc<()>,
}

impl Listing {
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the server's listing can fail where this one can't"
    )]
    pub(crate) fn next(&mut self) -> Result<Vec<Entry>, FolderFailure> {
        Ok(self.entries.by_ref().take(PAGE).collect())
    }

    #[expect(clippy::unused_self, reason = "the same call as the server's listing")]
    pub(crate) const fn skipped(&self) -> u32 {
        0
    }
}

#[derive(Debug)]
pub(crate) struct Opened {
    size: u64,
    rest: Vec<u8>,
    _open: Rc<()>,
}

impl Opened {
    pub(crate) const fn size(&self) -> u64 {
        self.size
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the server's file can fail where this one can't"
    )]
    pub(crate) fn read(&mut self) -> Result<Option<Vec<u8>>, FolderFailure> {
        let part: Vec<u8> = self.rest.drain(..self.rest.len().min(PART)).collect();
        Ok((!part.is_empty()).then_some(part))
    }
}

pub(crate) fn chosen() -> Vec<Folder> {
    current(|state| {
        granted(state, FOLDERS, "folders");
        state.folders.iter().map(|folder| folder.folder.clone()).collect()
    })
}

pub(crate) fn walk(folder: &str, endings: &[String]) -> Result<Listing, FolderFailure> {
    current(|state| {
        let wanted = |path: &str| {
            let ending = path.rsplit_once('.').map(|(_, ending)| ending);
            ending.is_some_and(|ending| endings.iter().any(|one| one.eq_ignore_ascii_case(ending)))
        };
        let folder = of(state, folder)?;
        let open = room(state)?;
        let files = folder.files.iter().filter(|(path, _)| wanted(path));
        let entries: Vec<Entry> = files.map(|(path, file)| entry(path, file)).collect();
        Ok(Listing {
            entries: entries.into_iter(),
            _open: open,
        })
    })
}

pub(crate) fn stat(folder: &str, path: &str) -> Result<Entry, FolderFailure> {
    current(|state| of(state, folder)?.file(path).map(|file| entry(path, file)))
}

pub(crate) fn open(folder: &str, path: &str, stamp: &str, offset: u64) -> Result<Opened, FolderFailure> {
    current(|state| {
        let folder = of(state, folder)?;
        let open = room(state)?;
        let bytes = &folder.with_stamp(path, stamp)?.bytes;
        let from = usize::try_from(offset).unwrap_or(usize::MAX).min(bytes.len());
        Ok(Opened {
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            rest: bytes.get(from..).unwrap_or_default().to_vec(),
            _open: open,
        })
    })
}

pub(crate) fn report(folder: &str, progress: Progress) {
    current(|state| {
        granted(state, FOLDERS, "folders");
        state.progress.insert(folder.to_owned(), progress);
    });
}

pub(crate) fn describe(folder: &str, paths: &[String]) -> Result<Vec<Option<AudioFile>>, FolderFailure> {
    current(|state| {
        let folder = of(state, folder)?;
        if paths.len() > MOST_AT_ONCE {
            return Err(FolderFailure::Refused(format!(
                "At most {MOST_AT_ONCE} files are read at once."
            )));
        }
        let files = paths.iter().map(|path| {
            folder.files.get(path).map(|file| AudioFile {
                stamp: file.stamp.clone(),
                tags: file.tags.clone(),
            })
        });
        Ok(files.collect())
    })
}

pub(crate) fn cover(folder: &str, path: &str, stamp: &str, _size: u32) -> Result<Option<Vec<u8>>, FolderFailure> {
    current(|state| Ok(of(state, folder)?.with_stamp(path, stamp)?.cover.clone()))
}
