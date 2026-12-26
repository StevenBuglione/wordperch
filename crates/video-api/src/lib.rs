use workspace_hack as _;

mod access;
#[cfg(feature = "contract")]
pub mod contract;
mod index;
mod links;
mod source;
mod trailers;

pub use access::Access;
pub use index::{Changes, Entry, Index};
pub use links::{Film, Found, Identity, Link, Links, Named, Relation, Saved, Subject, Wanted};
pub use source::{
    ClipKind, Failure, File, FilePlace, Format, IDENTIFIERS, Identifier, Item, Kind, LONGEST_ID, LONGEST_TITLE, Listed,
    Listing, MOST_ITEMS, MOST_LISTED, MOST_OF_A_SOURCE, NAME, Opened, Pending, Section, Source, Version,
};
pub use trailers::{Ages, GROWN_UP, Shown, Trailer, Trailers, Viewer, WithTrailer};
