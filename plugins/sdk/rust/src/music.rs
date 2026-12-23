#[doc(hidden)]
pub mod artwork;
#[doc(hidden)]
pub mod control;
#[doc(hidden)]
pub mod destinations;
#[doc(hidden)]
pub mod metadata;
#[expect(
    clippy::module_inception,
    reason = "each file is one interface, and this is the one called music"
)]
#[doc(hidden)]
pub mod music;
#[doc(hidden)]
pub mod stream;

use crate::service::ServiceError;

pub use artwork::{Artwork, Picture, PictureType};
pub use control::{Command, Control, NowPlaying, RepeatMode};
pub use destinations::{Destination, Destinations};
pub use metadata::{Details, Metadata};
pub use music::bindings::wordperch::plugin::music_types::{Item, Kind, MusicFailure};
pub use music::{Music, Page, View};
pub use stream::{AudioFormat, AudioInfo, Stream, Track};

pub const MOST_ITEMS: u32 = 100;
pub const LONGEST_ID: usize = 500;
pub const LARGEST_PICTURE: usize = 1024 * 1024;

impl AudioFormat {
    pub fn from_content_type(content_type: &str) -> Option<Self> {
        let mut parts = content_type.split(';').map(str::trim);
        let kind = parts.next()?.to_ascii_lowercase();
        Some(match kind.as_str() {
            "audio/mpeg" | "audio/mp3" => Self::Mp3,
            "audio/mp4" | "audio/m4a" | "audio/x-m4a" => Self::M4a,
            "audio/flac" | "audio/x-flac" => Self::Flac,
            "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => Self::Wav,
            "audio/opus" => Self::Opus,
            "audio/ogg" | "application/ogg" if parts.any(|part| part.to_ascii_lowercase().contains("opus")) => {
                Self::Opus
            }
            "audio/ogg" | "application/ogg" => Self::Ogg,
            _ => return None,
        })
    }
}

impl PictureType {
    pub fn from_content_type(content_type: &str) -> Option<Self> {
        match content_type.split(';').next()?.trim().to_ascii_lowercase().as_str() {
            "image/jpeg" => Some(Self::Jpeg),
            "image/png" => Some(Self::Png),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

impl MusicFailure {
    pub const fn from_status(status: u16, retry_after: Option<u32>) -> Option<Self> {
        match status {
            200..=299 | 416 => None,
            401 | 403 => Some(Self::NotSignedIn),
            404 | 410 => Some(Self::NotFound),
            415 => Some(Self::CannotPlay),
            429 => Some(Self::Busy(retry_after)),
            500..=599 => Some(Self::Unreachable),
            _ => Some(Self::Failed(String::new())),
        }
    }
}

impl From<ServiceError> for MusicFailure {
    fn from(error: ServiceError) -> Self {
        match error {
            ServiceError::KeyRejected => Self::NotSignedIn,
            ServiceError::Timeout | ServiceError::Failed(_) => Self::Unreachable,
            ServiceError::Refused(reason) => Self::Failed(reason),
        }
    }
}
