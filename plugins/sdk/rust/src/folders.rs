use crate::music::MusicFailure;

#[doc(hidden)]
#[expect(clippy::same_length_and_capacity, reason = "wit-bindgen generates this code")]
pub mod bindings {
    wit_bindgen::generate!({
        world: "folders-plugin",
        path: "wit",
        additional_derives: [PartialEq, Eq],
    });
}

#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::folders as host;
#[cfg(target_arch = "wasm32")]
use bindings::wordperch::plugin::folders as host;
pub use bindings::wordperch::plugin::folders::{Entry, Folder, FolderFailure, Problem, Progress};

#[derive(Debug)]
pub struct Walk(host::Listing);

#[derive(Debug)]
pub struct Opened(host::Opened);

pub fn chosen() -> Vec<Folder> {
    host::chosen()
}

pub fn walk(folder: &str, endings: &[&str]) -> Result<Walk, FolderFailure> {
    let endings: Vec<String> = endings.iter().map(|ending| (*ending).to_owned()).collect();
    host::walk(folder, &endings).map(Walk)
}

pub fn stat(folder: &str, path: &str) -> Result<Entry, FolderFailure> {
    host::stat(folder, path)
}

pub fn open(folder: &str, path: &str, stamp: &str, offset: u64) -> Result<Opened, FolderFailure> {
    host::open(folder, path, stamp, offset).map(Opened)
}

pub fn report(folder: &str, progress: Progress) {
    host::report(folder, progress);
}

impl Walk {
    pub fn next_files(&mut self) -> Result<Vec<Entry>, FolderFailure> {
        self.0.next()
    }

    pub fn skipped(&self) -> u32 {
        self.0.skipped()
    }
}

impl Opened {
    pub fn size(&self) -> u64 {
        self.0.size()
    }

    pub fn read(&mut self) -> Result<Option<Vec<u8>>, FolderFailure> {
        self.0.read()
    }

    pub fn all(&mut self, limit: usize) -> Result<Vec<u8>, FolderFailure> {
        let mut whole = Vec::new();
        while let Some(part) = self.read()? {
            if whole.len() + part.len() > limit {
                return Err(FolderFailure::Refused(format!(
                    "The file is larger than {limit} bytes."
                )));
            }
            whole.extend(part);
        }
        Ok(whole)
    }
}

impl From<FolderFailure> for MusicFailure {
    fn from(failure: FolderFailure) -> Self {
        match failure {
            FolderFailure::NotFound => Self::NotFound,
            FolderFailure::Changed => Self::Busy(None),
            FolderFailure::Unavailable | FolderFailure::TooLarge | FolderFailure::ReaderUnavailable => {
                Self::Unreachable
            }
            FolderFailure::Refused(reason) => Self::Failed(reason),
        }
    }
}
