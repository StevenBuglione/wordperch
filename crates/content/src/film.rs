use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const MOST_FILMS: usize = 64;
pub const MOST_MARKS: usize = 500;
pub const LONGEST_MARK: usize = 200;
pub const MOST_SUBTITLES: usize = 40;
pub const MOST_LINES: usize = 10_000;
pub const LONGEST_LINE: usize = 1_000;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subtitles {
    pub track: u64,
    pub language: Option<String>,
    pub name: Option<String>,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Words {
    pub file: PathBuf,
    pub language: Option<String>,
}

pub fn words(helper: &Helper, files: Vec<Words>) -> Result<Vec<Vec<Line>>, HelperError> {
    let asked = files.len();
    match helper.run(Job::FilmWords { files })? {
        Reply::Done {
            result: JobResult::FilmWords { files },
        } if files.len() == asked => Ok(files),
        Reply::Done { .. } | Reply::Failed { .. } => {
            Err(std::io::Error::other("the helper did not answer for every file of subtitles").into())
        }
    }
}

pub fn subtitles(helper: &Helper, file: PathBuf) -> Result<Vec<Subtitles>, HelperError> {
    match helper.run(Job::FilmSubtitles { file })? {
        Reply::Done {
            result: JobResult::FilmSubtitles { tracks },
        } => Ok(tracks),
        Reply::Done { .. } | Reply::Failed { .. } => {
            Err(std::io::Error::other("the helper did not answer with subtitles").into())
        }
    }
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
