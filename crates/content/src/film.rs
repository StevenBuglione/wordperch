use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const MOST_FILMS: usize = 64;
pub const MOST_MARKS: usize = 500;
pub const LONGEST_MARK: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub start_ms: u64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Film {
    pub duration_ms: Option<u64>,
    pub picture: Option<String>,
    pub width: u32,
    pub height: u32,
    pub sounds: Vec<String>,
    pub marks: Vec<Mark>,
}

pub fn read(helper: &Helper, files: Vec<PathBuf>) -> Result<Vec<Option<Film>>, HelperError> {
    let asked = files.len();
    match helper.run(Job::FilmRead { files })? {
        Reply::Done {
            result: JobResult::Films { films },
        } if films.len() == asked => Ok(films),
        Reply::Done { .. } | Reply::Failed { .. } => {
            Err(std::io::Error::other("the helper did not answer for every film").into())
        }
    }
}
