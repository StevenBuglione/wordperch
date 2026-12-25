use sha2::{Digest as _, Sha256};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

pub const SMALL_WIDTH: u32 = 240;
pub const MEDIUM_WIDTH: u32 = 540;
pub const LARGE_WIDTH: u32 = 1200;
pub const LARGEST_FILE: usize = 10 * 1024 * 1024;

pub const SIZED_AS: &str = "cover-sizes-1";

const DRAWN_AS: &[u8] = b"portrait-1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub version: String,
    pub width: u32,
    pub height: u32,
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sizes {
    pub small: Vec<u8>,
    pub medium: Vec<u8>,
}

#[must_use]
pub fn version(bytes: &[u8]) -> String {
    let digest = Sha256::new().chain_update(DRAWN_AS).chain_update(bytes).finalize();
    digest
        .iter()
        .take(16)
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|half| char::from_digit(u32::from(half), 16))
        .collect()
}

pub fn portrait(helper: &Helper, bytes: &[u8]) -> Result<Option<Drawn>, HelperError> {
    if bytes.is_empty() || bytes.len() > LARGEST_FILE {
        return Ok(None);
    }
    let folder = tempfile::tempdir()?;
    let [from, small, large] = ["from", "small.jpg", "large.jpg"].map(|name| folder.path().join(name));
    std::fs::write(&from, bytes)?;
    let job = Job::Portrait {
        from,
        small: small.clone(),
        large: large.clone(),
    };
    match helper.run(job)? {
        Reply::Done {
            result: JobResult::Portrait { width, height },
        } => Ok(Some(Drawn {
            version: version(bytes),
            width,
            height,
            small: std::fs::read(small)?,
            large: std::fs::read(large)?,
        })),
        Reply::Done { .. } | Reply::Failed { .. } => Ok(None),
    }
}

pub fn sizes(helper: &Helper, bytes: &[u8]) -> Result<Option<Sizes>, HelperError> {
    if bytes.is_empty() || bytes.len() > LARGEST_FILE {
        return Ok(None);
    }
    let folder = tempfile::tempdir()?;
    let [from, small, medium] = ["from", "small", "medium"].map(|name| folder.path().join(name));
    std::fs::write(&from, bytes)?;
    let job = Job::CoverSizes {
        from,
        small: small.clone(),
        medium: medium.clone(),
    };
    match helper.run(job)? {
        Reply::Done {
            result: JobResult::Portrait { .. },
        } => Ok(Some(Sizes {
            small: std::fs::read(small)?,
            medium: std::fs::read(medium)?,
        })),
        Reply::Done { .. } | Reply::Failed { .. } => Ok(None),
    }
}
