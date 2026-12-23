use std::cell::RefCell;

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
        world: "music-stream-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::stream::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/music-types@2.0.0": crate::music::music::bindings::wordperch::plugin::music_types },
    });
}

use bindings::exports::wordperch::plugin::music_stream as exports;
pub use exports::{AudioFormat, AudioInfo};

pub trait Track {
    fn info(&self) -> AudioInfo;
    fn next(&mut self) -> Result<Option<Vec<u8>>, MusicFailure>;
}

pub trait Stream {
    fn open(&self, track: &str, offset: u64) -> Result<Box<dyn Track>, MusicFailure>;
}

#[doc(hidden)]
pub struct Opened(RefCell<Box<dyn Track>>);

impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Opened").finish_non_exhaustive()
    }
}

impl exports::GuestAudio for Opened {
    fn info(&self) -> AudioInfo {
        self.0.borrow().info()
    }

    fn next(&self) -> Result<Option<Vec<u8>>, MusicFailure> {
        self.0.borrow_mut().next()
    }
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Stream,
{
    type Audio = Opened;

    fn open(track: String, offset: u64) -> Result<exports::Audio, MusicFailure> {
        T::with(|plugin| plugin.open(&track, offset)).map(|track| exports::Audio::new(Opened(RefCell::new(track))))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
