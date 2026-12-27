use workspace_hack as _;

mod access;
#[cfg(feature = "contract")]
pub mod contract;
mod films;
mod index;
mod links;
mod source;
mod trailers;
mod watching;

pub use access::{Access, Admitted};
pub use films::{About, Card, Contents, Films, Mark, Order, Page, Place, Playable, Season, Shelf, Within};
pub use index::{Changes, Entry, Index};
pub use links::{Film, Found, Identity, Link, Links, Named, Relation, Saved, Subject, Wanted};
pub use source::{
    ClipKind, Description, Drawn, Failure, File, FilePlace, Format, IDENTIFIERS, Identifier, Item, Kind, LONGEST_ID,
    LONGEST_SUMMARY, LONGEST_TITLE, Listed, Listing, MOST_BESIDE, MOST_GENRES, MOST_ITEMS, MOST_LISTED,
    MOST_OF_A_SOURCE, NAME, Opened, Pending, Picture, PictureKind, Section, Source, Subtitled, Subtitles, Version,
};
pub use trailers::{Ages, GROWN_UP, Shown, Trailer, Trailers, Viewer, WithTrailer};
pub use watching::{FINISHED_PERCENT, Report, STARTED_MS, Watched, Watching};
