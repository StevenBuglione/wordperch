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
        world: "music-metadata-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::metadata::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/music-types@2.0.0": crate::music::music::bindings::wordperch::plugin::music_types },
    });
}

use bindings::exports::wordperch::plugin::music_metadata as exports;
pub use exports::Details;

pub trait Metadata {
    fn describe(&self, ids: &[String]) -> Result<Vec<Details>, MusicFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Metadata,
{
    fn describe(ids: Vec<String>) -> Result<Vec<Details>, MusicFailure> {
        T::with(|plugin| plugin.describe(&ids))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
