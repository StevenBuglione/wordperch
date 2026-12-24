use crate::folders::FolderFailure;
#[cfg(target_arch = "wasm32")]
use crate::folders::bindings::wordperch::plugin::audio_files as host;
pub use crate::folders::bindings::wordperch::plugin::audio_files::{AudioFile, FileFormat, Tags};
use crate::music::AudioFormat;
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::folders as host;

pub const MOST_AT_ONCE: usize = 64;

pub fn describe(folder: &str, paths: &[String]) -> Result<Vec<Option<AudioFile>>, FolderFailure> {
    host::describe(folder, paths)
}

pub fn cover(folder: &str, path: &str, stamp: &str, size: u32) -> Result<Option<Vec<u8>>, FolderFailure> {
    host::cover(folder, path, stamp, size)
}

impl From<FileFormat> for AudioFormat {
    fn from(format: FileFormat) -> Self {
        match format {
            FileFormat::Mp3 => Self::Mp3,
            FileFormat::M4a => Self::M4a,
            FileFormat::Flac => Self::Flac,
            FileFormat::Wav => Self::Wav,
            FileFormat::Ogg => Self::Ogg,
            FileFormat::Opus => Self::Opus,
        }
    }
}
