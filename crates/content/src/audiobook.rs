use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::audio::{AudioFormat, MOST_FILES};
use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const MOST_MARKS: usize = 5000;
pub const LONGEST_ABOUT: usize = 8000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub title: Option<String>,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub format: Option<AudioFormat>,
    pub locked: bool,
    pub length_ms: Option<u64>,
    pub title: Option<String>,
    pub album: Option<String>,
    pub author: Option<String>,
    pub narrator: Option<String>,
    pub series: Option<String>,
    #[serde(default)]
    pub series_number: Option<f64>,
    pub language: Option<String>,
    pub about: Option<String>,
    pub year: Option<u32>,
    #[serde(default)]
    pub isbn: Option<String>,
    pub disc: Option<u32>,
    pub number: Option<u32>,
    pub cover: bool,
    pub marks: Vec<Mark>,
}

impl Recording {
    #[must_use]
    pub const fn plays(&self) -> bool {
        self.format.is_some() && !self.locked
    }
}

pub fn recordings(helper: &Helper, files: Vec<PathBuf>) -> Result<Vec<Option<Recording>>, HelperError> {
    debug_assert!(files.len() <= MOST_FILES, "the caller asks for a few files at a time");
    let asked = files.len();
    match helper.run(Job::Audiobook { files })? {
        Reply::Done {
            result: JobResult::Audiobook { recordings },
        } if recordings.len() == asked => Ok(recordings),
        Reply::Done { .. } | Reply::Failed { .. } => {
            Err(std::io::Error::other("the helper did not answer for every file").into())
        }
    }
}
