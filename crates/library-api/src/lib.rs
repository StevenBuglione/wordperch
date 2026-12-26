use workspace_hack as _;

pub mod bookmarks;
pub mod catalog;
#[cfg(feature = "contract")]
pub mod contract;
pub mod copies;
pub mod cover_checks;
pub mod events;
pub mod first_published;
pub mod fitting;
pub mod fonts;
pub mod highlights;
pub mod home;
pub mod inbox;
pub mod loans;
pub mod members;
pub mod notebook;
pub mod notes;
pub mod offline;
pub mod own_covers;
pub mod own_details;
pub mod people;
pub mod recordings;
pub mod shelves;
pub mod showcase;
pub mod source;
pub mod suggestions;
pub mod tidy;
pub mod works;

#[derive(Debug, Clone, Copy)]
pub struct ReaderEdition<'a> {
    pub principal: &'a str,
    pub book: &'a str,
    pub edition: &'a str,
}
