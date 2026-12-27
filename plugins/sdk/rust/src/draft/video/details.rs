use super::VideoFailure;
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "video-details-plugin",
        path: "draft",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::draft::video::details::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:draft/video-types@0.1.0": crate::draft::video::listing::bindings::wordperch::draft::video_types },
    });
}

use bindings::exports::wordperch::draft::video_details as exports;
pub use exports::Description;

pub trait VideoDetails {
    fn details(&self, ids: &[String]) -> Result<Vec<Description>, VideoFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: VideoDetails,
{
    fn details(ids: Vec<String>) -> Result<Vec<Description>, VideoFailure> {
        T::with(|plugin| plugin.details(&ids))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
