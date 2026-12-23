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
        world: "music-control-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::control::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/music-types@2.0.0": crate::music::music::bindings::wordperch::plugin::music_types },
    });
}

use bindings::exports::wordperch::plugin::music_control as exports;
pub use exports::{Command, NowPlaying, RepeatMode};

pub trait Control {
    fn control(&self, command: Command, destination: Option<&str>) -> Result<(), MusicFailure>;
    fn now(&self, destination: Option<&str>) -> Result<NowPlaying, MusicFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Control,
{
    fn control(command: Command, destination: Option<String>) -> Result<(), MusicFailure> {
        T::with(|plugin| plugin.control(command, destination.as_deref()))
    }

    fn now(destination: Option<String>) -> Result<NowPlaying, MusicFailure> {
        T::with(|plugin| plugin.now(destination.as_deref()))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
