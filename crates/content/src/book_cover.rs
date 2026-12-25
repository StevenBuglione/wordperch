use std::path::Path;

use crate::epub;
use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const RULES: &[u8] = b"book-cover-1";
pub const SIDE: u32 = 960;
pub const NARROWEST: f64 = 0.5;
pub const WIDEST: f64 = 1.0;

fn inside(book: &Path) -> Option<Vec<u8>> {
    let entry = epub::catalog(book).ok()?.cover?;
    epub::image(book, &entry).map(|(bytes, _)| bytes)
}

pub fn whole(helper: &Helper, book: &Path, library: &[u8]) -> Result<Option<Vec<u8>>, HelperError> {
    let Some(picture) = inside(book) else { return Ok(None) };
    from_picture(helper, &picture, library)
}

pub fn from_picture(helper: &Helper, picture: &[u8], library: &[u8]) -> Result<Option<Vec<u8>>, HelperError> {
    let folder = tempfile::tempdir()?;
    let [file, shown, output] = ["file", "library", "whole.jpg"].map(|name| folder.path().join(name));
    std::fs::write(&file, picture)?;
    std::fs::write(&shown, library)?;
    let job = Job::BookCover {
        file,
        library: shown,
        output: output.clone(),
    };
    match helper.run(job)? {
        Reply::Done {
            result: JobResult::BookCover { whole: true },
        } => Ok(Some(std::fs::read(output)?)),
        Reply::Done { .. } | Reply::Failed { .. } => Ok(None),
    }
}
