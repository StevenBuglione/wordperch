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
        world: "music-destinations-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::destinations::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/music-types@2.0.0": crate::music::music::bindings::wordperch::plugin::music_types },
    });
}

use bindings::exports::wordperch::plugin::music_destinations as exports;
pub use exports::Destination;

pub trait Destinations {
    fn destinations(&self) -> Result<Vec<Destination>, MusicFailure>;
    fn choose(&self, id: &str) -> Result<(), MusicFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Destinations,
{
    fn destinations() -> Result<Vec<Destination>, MusicFailure> {
        T::with(Destinations::destinations)
    }

    fn choose(id: String) -> Result<(), MusicFailure> {
        T::with(|plugin| plugin.choose(&id))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
