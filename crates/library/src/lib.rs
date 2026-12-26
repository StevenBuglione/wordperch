use workspace_hack as _;

macro_rules! printed {
    ($row:literal, $at:literal) => {
        concat!(
            "(SELECT c.number FROM reading_chapter c WHERE c.edition_id=",
            $row,
            ".edition_id AND c.href=",
            $row,
            ".href AND c.utf16_offset<=",
            $row,
            ".",
            $at,
            " ORDER BY c.utf16_offset DESC LIMIT 1)"
        )
    };
}

pub mod bookmarks;
pub mod catalog;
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
pub mod matching;
pub mod members;
pub mod notebook;
pub mod notes;
pub mod offline;
mod own_covers;
mod own_details;
pub mod people;
mod reading;
pub mod shelves;
pub mod showcase;
pub mod source;
pub mod suggestions;
mod tidy;
pub mod works;

use wordperch_store::{Error, Result};

pub(crate) fn random_id(prefix: &str) -> Result<String> {
    use base64::Engine as _;
    let mut bytes = [0_u8; 12];
    getrandom::fill(&mut bytes).map_err(|e| Error::Random(e.to_string()))?;
    Ok(format!(
        "{prefix}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    ))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Library;
