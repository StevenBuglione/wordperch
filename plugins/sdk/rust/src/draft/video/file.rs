use super::{FilePlace, VideoFailure};
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "video-file-plugin",
        path: "draft",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::draft::video::file::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:draft/video-types@0.1.0": crate::draft::video::listing::bindings::wordperch::draft::video_types },
    });
}

use bindings::exports::wordperch::draft::video_file as exports;

pub trait VideoFile {
    fn file(&self, item: &str, version: &str) -> Result<FilePlace, VideoFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: VideoFile,
{
    fn file(item: String, version: String) -> Result<FilePlace, VideoFailure> {
        T::with(|plugin| plugin.file(&item, &version))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
