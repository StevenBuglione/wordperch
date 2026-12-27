#[doc(hidden)]
pub mod artwork;
#[doc(hidden)]
pub mod details;
#[doc(hidden)]
pub mod file;
#[doc(hidden)]
pub mod listing;
#[doc(hidden)]
pub mod subtitles;

use crate::folders::FolderFailure;

pub use artwork::{Drawn, Picture, PictureKind, PicturePlace, VideoArtwork};
pub use details::{Description, VideoDetails};
pub use file::VideoFile;
pub use listing::bindings::wordperch::draft::video_types::{
    ClipKind, FilePlace, Identifier, Item, Kind, Section, Version, VideoFailure,
};
pub use listing::{Listed, Listing, Video};
pub use subtitles::{Spoken, Subtitled, VideoSubtitles};

pub const FILE: &str = "FILE";
pub const MOST_LISTED: usize = 1_000;
pub const MOST_ITEMS: usize = 100;
pub const LONGEST_ID: usize = 500;
pub const LONGEST_TITLE: usize = 500;
pub const LONGEST_SUMMARY: usize = 10_000;

impl From<FolderFailure> for VideoFailure {
    fn from(failure: FolderFailure) -> Self {
        match failure {
            FolderFailure::NotFound => Self::NotFound,
            FolderFailure::Changed => Self::Busy(None),
            FolderFailure::Unavailable | FolderFailure::TooLarge | FolderFailure::ReaderUnavailable => {
                Self::Unreachable
            }
            FolderFailure::Refused(reason) => Self::Failed(reason),
        }
    }
}
