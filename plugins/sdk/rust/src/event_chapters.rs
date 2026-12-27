use std::cell::RefCell;

use crate::ReaderEvent;
use crate::plugin::Exports;

#[doc(hidden)]
#[expect(clippy::same_length_and_capacity, reason = "wit-bindgen generates this code")]
pub mod bindings {
    wit_bindgen::generate!({
        world: "event-chapters-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::event_chapters::bindings",
    });
}

use bindings::exports::wordperch::plugin::event_chapters as exports;

struct Named {
    event: String,
    chapter: String,
}

thread_local! {
    static NAMED: RefCell<Option<Named>> = const { RefCell::new(None) };
}

pub(crate) fn told(event: String, chapter: String) {
    NAMED.set(Some(Named { event, chapter }));
}

pub fn chapter_name(event: &ReaderEvent) -> Option<String> {
    NAMED.with_borrow(|named| {
        let of_this_event = named.as_ref().filter(|named| named.event == event.id);
        of_this_event.map(|named| named.chapter.clone())
    })
}

impl<T: Exports> exports::Guest for T {
    fn named(event: String, name: String) {
        told(event, name);
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
