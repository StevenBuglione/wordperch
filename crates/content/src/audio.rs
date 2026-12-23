use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const MOST_FILES: usize = 64;
pub const LONGEST_TEXT: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Mp3,
    M4a,
    Flac,
    Wav,
    Ogg,
    Opus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tags {
    pub format: AudioFormat,
    pub seconds: Option<u32>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub disc: Option<u32>,
    pub number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CoverIn {
    Song(PathBuf),
    Picture(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    Tags(Vec<Option<Tags>>),
    Cover(bool),
}

pub fn tags(helper: &Helper, files: Vec<PathBuf>) -> Result<Vec<Option<Tags>>, HelperError> {
    let asked = files.len();
    match helper.run(Job::AudioTags { files })? {
        Reply::Done {
            result: JobResult::Audio(Answer::Tags(files)),
        } if files.len() == asked => Ok(files),
        Reply::Done { .. } | Reply::Failed { .. } => {
            Err(std::io::Error::other("the helper did not answer for every song").into())
        }
    }
}

pub fn cover(helper: &Helper, from: CoverIn, size: u32, output: &Path) -> Result<bool, HelperError> {
    let job = Job::AudioCover {
        from,
        size,
        output: output.to_path_buf(),
    };
    match helper.run(job)? {
        Reply::Done {
            result: JobResult::Audio(Answer::Cover(found)),
        } => Ok(found),
        Reply::Done { .. } | Reply::Failed { .. } => Ok(false),
    }
}
