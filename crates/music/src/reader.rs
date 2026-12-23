use std::fmt::Debug;
use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

use wordperch_content::audio::{self, CoverIn, Tags};
use wordperch_content::helper::{Helper, HelperError, Limits};
use wordperch_music_api::LARGEST_PICTURE;

const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(30),
    memory_bytes: 512 << 20,
    cpu_seconds: 30,
    file_bytes: 64 << 20,
    output_bytes: 4 << 20,
};

pub(crate) trait Reader: Send + Sync + Debug {
    fn tags(&self, songs: Vec<PathBuf>) -> Option<Vec<Option<Tags>>>;
    fn cover(&self, from: CoverIn, size: u32) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Sandboxed;

fn halved(helper: &Helper, songs: &[PathBuf]) -> Option<Vec<Option<Tags>>> {
    match audio::tags(helper, songs.to_vec()) {
        Ok(tags) => Some(tags),
        Err(HelperError::Start(_)) => None,
        Err(_) if songs.len() <= 1 => Some(vec![None; songs.len()]),
        Err(_) => {
            let (first, second) = songs.split_at(songs.len() / 2);
            let mut both = halved(helper, first)?;
            both.extend(halved(helper, second)?);
            Some(both)
        }
    }
}

impl Reader for Sandboxed {
    fn tags(&self, songs: Vec<PathBuf>) -> Option<Vec<Option<Tags>>> {
        halved(&Helper::locate(LIMITS).ok()?, &songs)
    }

    fn cover(&self, from: CoverIn, size: u32) -> Option<Vec<u8>> {
        let helper = Helper::locate(LIMITS).ok()?;
        let output = tempfile::NamedTempFile::new().ok()?;
        if !audio::cover(&helper, from, size, output.path()).ok()? {
            return None;
        }
        let drawn = File::open(output.path()).ok()?;
        let small = drawn.metadata().ok()?.len() <= u64::try_from(LARGEST_PICTURE).ok()?;
        small.then(|| std::fs::read(output.path()).ok()).flatten()
    }
}
