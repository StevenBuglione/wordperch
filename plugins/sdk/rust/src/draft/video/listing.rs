use super::{Item, Section, VideoFailure};
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "video-plugin",
        path: "draft",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::draft::video::listing::bindings",
        additional_derives: [PartialEq, Eq],
        generate_unused_types: true,
    });
}

use bindings::exports::wordperch::draft::video as exports;
pub use exports::{Listed, Listing};

pub trait Video {
    fn sections(&self) -> Result<Vec<Section>, VideoFailure>;
    fn catalogue(&self, after: Option<&str>) -> Result<Listing, VideoFailure>;
    fn items(&self, ids: &[String]) -> Result<Vec<Item>, VideoFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Video,
{
    fn sections() -> Result<Vec<Section>, VideoFailure> {
        T::with(Video::sections)
    }

    fn catalogue(after: Option<String>) -> Result<Listing, VideoFailure> {
        T::with(|plugin| plugin.catalogue(after.as_deref()))
    }

    fn items(ids: Vec<String>) -> Result<Vec<Item>, VideoFailure> {
        T::with(|plugin| plugin.items(&ids))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
