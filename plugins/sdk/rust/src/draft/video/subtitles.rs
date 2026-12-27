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
        world: "video-subtitles-plugin",
        path: "draft",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::draft::video::subtitles::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:draft/video-types@0.1.0": crate::draft::video::listing::bindings::wordperch::draft::video_types },
    });
}

use bindings::exports::wordperch::draft::video_subtitles as exports;
pub use exports::{Spoken, Subtitled};

pub trait VideoSubtitles {
    fn subtitles(&self, ids: &[String]) -> Result<Vec<Subtitled>, VideoFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: VideoSubtitles,
{
    fn subtitles(ids: Vec<String>) -> Result<Vec<Subtitled>, VideoFailure> {
        T::with(|plugin| plugin.subtitles(&ids))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
