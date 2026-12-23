use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
mod folders;
mod source;

pub use folders::{Access, Folder, Folders, HELD_FOR, MOST_FOLDERS, Overview, Place, Places, Report};
pub use source::{
    Audio, Capabilities, Command, Control, Destination, Details, Extra, Failure, Format, Info, Item, Kind,
    LARGEST_PICTURE, LARGEST_SIZE, LONGEST_ID, LONGEST_SEARCH, List, MOST_DESTINATIONS, MOST_ITEMS, Now, Page, Pending,
    Picture, PictureType, Plays, Repeat, SMALLEST_SIZE, Source, View,
};

pub const OWN: &str = "server";
