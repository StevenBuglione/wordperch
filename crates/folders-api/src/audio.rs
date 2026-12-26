use std::fs::File;

use wordperch_core::db::Db;

use crate::Job;

pub const PROTECTED: [&str; 3] = ["aa", "aax", "aaxc"];
pub const PLAYABLE: [&str; 8] = ["mp3", "m4b", "m4a", "flac", "ogg", "oga", "opus", "wav"];
const COVERS: [&str; 4] = ["cover", "folder", "front", "poster"];
const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

fn one_of(suffix: &str, known: &[&str]) -> bool {
    known.iter().any(|known| suffix.eq_ignore_ascii_case(known))
}

#[must_use]
pub fn is_protected(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, suffix)| one_of(suffix, &PROTECTED))
}

#[must_use]
pub fn is_audio(name: &str) -> bool {
    is_protected(name)
        || name
            .rsplit_once('.')
            .is_some_and(|(_, suffix)| one_of(suffix, &PLAYABLE))
}

#[must_use]
pub fn is_cover(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, suffix)| one_of(stem, &COVERS) && one_of(suffix, &PICTURES))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFile {
    pub path: String,
    pub stamp: String,
}

pub trait Audio<D: Db> {
    fn audio_folder(db: &D::Conn, job: Job<'_>) -> Result<File, D::Failure>;
    fn audio_files(folder: &File) -> Result<Vec<AudioFile>, D::Failure>;
    fn audio_file(folder: &File, path: &str) -> Result<(File, String), D::Failure>;
}
