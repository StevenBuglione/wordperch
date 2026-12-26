use std::marker::PhantomData;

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

pub mod account;
pub mod archive;
pub mod display;
pub mod edition;
pub mod evidence;
pub mod export;
pub mod feedback;
pub mod forget;
pub mod inbox;
mod inflate;
pub mod marks;
mod music;
pub mod position;
pub mod prepared;
mod printed;
pub mod remote;
pub mod restore;
pub mod shared;
pub mod stats;
mod text;
mod unzip;

#[derive(Debug, Clone, Copy, Default)]
pub struct Reading<L>(PhantomData<fn() -> L>);
