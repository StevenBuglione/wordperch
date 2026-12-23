use super::MusicFailure;
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "music-artwork-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::artwork::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/music-types@2.0.0": crate::music::music::bindings::wordperch::plugin::music_types },
    });
}

use bindings::exports::wordperch::plugin::music_artwork as exports;
pub use exports::{Picture, PictureType};

pub trait Artwork {
    fn artwork(&self, id: &str, size: u32) -> Result<Option<Picture>, MusicFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Artwork,
{
    fn artwork(id: String, size: u32) -> Result<Option<Picture>, MusicFailure> {
        T::with(|plugin| plugin.artwork(&id, size))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
