use super::{Item, MusicFailure};
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "background-music-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::music::music::bindings",
        additional_derives: [PartialEq, Eq],
        additional_derives_ignore: ["opened"],
        with: { "wordperch:plugin/service@2.0.0": crate::bindings::wordperch::plugin::service },
    });
}

use bindings::exports::wordperch::plugin::music as exports;
pub use exports::{Page, View};

pub trait Music {
    fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure>;
    fn find(&self, id: &str) -> Result<Item, MusicFailure>;
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Music,
{
    fn browse(view: View, cursor: Option<String>, limit: u32) -> Result<Page, MusicFailure> {
        T::with(|plugin| plugin.browse(view, cursor.as_deref(), limit))
    }

    fn find(id: String) -> Result<Item, MusicFailure> {
        T::with(|plugin| plugin.find(&id))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
