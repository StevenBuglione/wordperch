use std::collections::BTreeMap;
use std::fs::File;

use rusqlite::Connection;
use wordperch_folders_api::Job;
use wordperch_folders_api::audio::{Audio, AudioFile, is_audio, is_cover};
use wordperch_store::{Result, Sqlite};

use crate::{Folders, files, index};

fn wanted(name: &str) -> bool {
    is_audio(name) || is_cover(name)
}

impl Audio<Sqlite> for Folders {
    #[inline]
    fn audio_folder(db: &Connection, job: Job<'_>) -> Result<File> {
        index::open(db, job, false)
    }

    #[inline]
    fn audio_files(folder: &File) -> Result<Vec<AudioFile>> {
        let mut found = BTreeMap::new();
        files::walk_for(folder, "", wanted, &mut found)?;
        let found = found.into_iter().map(|(path, stamp)| AudioFile { path, stamp });
        Ok(found.collect())
    }

    #[inline]
    fn audio_file(folder: &File, path: &str) -> Result<(File, String)> {
        let file = files::open_one(folder, path, wanted)?;
        let stamp = files::stamp(&file.metadata().map_err(|_| files::OFFLINE)?);
        Ok((file, stamp))
    }
}
