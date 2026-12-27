pub mod audio_files;
pub mod backup_storage;
#[cfg(not(target_arch = "wasm32"))]
pub mod contract;
mod contributions;
pub mod draft;
pub mod event_chapters;
pub mod facts;
pub mod folders;
mod imports;
pub mod manifest;
pub mod media;
pub mod music;
mod plugin;
pub mod records;
mod router;
pub mod service;
pub mod sha256;
mod speech;
pub mod text;
mod view;

#[cfg(not(target_arch = "wasm32"))]
pub mod test_host;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "sdk",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_world",
        default_bindings_module: "wordperch_plugin::bindings",
        additional_derives: [PartialEq, Eq],
    });
}

pub use contributions::contribution_problems;
pub use event_chapters::chapter_name;
#[cfg(feature = "fixture")]
pub use imports::testing;
pub use imports::{clock, http, library, log, reader_storage, settings, storage};
pub use plugin::Plugin;
pub use router::{Handler, Router, match_path};
pub use speech::times as speech_times;
pub use speech::times::{Word, WordPlaces};
pub use speech::{Audio, MOST_TEXT, Reading, SpeechFailure, SpeechRequest, Voice};
pub use text::java_double;
pub use view::{ButtonStyle, ChoiceOption, TextStyle, ViewNode, limits as view_limits};

pub use bindings::exports::wordperch::plugin::assistants::{Passage, Question, Summary};
pub use bindings::exports::wordperch::plugin::endpoints::{Request, Response};
pub use bindings::exports::wordperch::plugin::hooks::{
    EventBook, EventChapter, EventHighlight, EventQuiz, HookFailure, ReaderEvent,
};
pub use bindings::exports::wordperch::plugin::metadata::MetadataCandidate;
pub use bindings::exports::wordperch::plugin::plugin::{
    Contributions, Destination, Endpoint, Hook, MetadataSource, ReadingAssistant, Schedule, View,
};
pub use bindings::exports::wordperch::plugin::views::{ViewAction, ViewRequest};
pub use bindings::wordperch::plugin::http::{HttpError, HttpResult};
pub use bindings::wordperch::plugin::library::BookFacts;
pub use bindings::wordperch::plugin::types::{Access, BookQuery, Caller, Method, ViewSlot};

#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        #[doc(hidden)]
        struct __WordPerchExports;

        impl $crate::__private::Exports for __WordPerchExports {
            type Plugin = $plugin;

            fn with<R>(call: impl FnOnce(&$plugin) -> R) -> R {
                ::std::thread_local! {
                    static PLUGIN: $plugin = <$plugin as ::core::default::Default>::default();
                }
                PLUGIN.with(call)
            }
        }

        #[cfg(target_arch = "wasm32")]
        $crate::bindings::export_world!(__WordPerchExports with_types_in $crate::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || <__WordPerchExports as $crate::__private::Exports>::with(|_| ());
    };
    ($plugin:ty, backup_storage) => {
        $crate::export!($plugin);

        #[cfg(target_arch = "wasm32")]
        $crate::backup_storage::bindings::export_part!(__WordPerchExports with_types_in $crate::backup_storage::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || $crate::backup_storage::exported::<__WordPerchExports>();
    };
    ($plugin:ty, word_times) => {
        $crate::export!($plugin);

        #[cfg(target_arch = "wasm32")]
        $crate::speech_times::bindings::export_part!(__WordPerchExports with_types_in $crate::speech_times::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || $crate::speech_times::exported::<__WordPerchExports>();
    };
    ($plugin:ty, chapter_names) => {
        $crate::export!($plugin);

        #[cfg(target_arch = "wasm32")]
        $crate::event_chapters::bindings::export_part!(__WordPerchExports with_types_in $crate::event_chapters::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || $crate::event_chapters::exported::<__WordPerchExports>();
    };
    ($plugin:ty, facts) => {
        $crate::export!($plugin);

        #[cfg(target_arch = "wasm32")]
        $crate::facts::bindings::export_part!(__WordPerchExports with_types_in $crate::facts::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || $crate::facts::exported::<__WordPerchExports>();
    };
    ($plugin:ty, music $(, $capability:ident)*) => {
        $crate::export!($plugin);
        $crate::__export_music!(music);
        $($crate::__export_music!($capability);)*
    };
    ($plugin:ty, video, file) => {
        $crate::export!($plugin);

        #[cfg(target_arch = "wasm32")]
        const _: () = {
            $crate::draft::video::listing::bindings::export_part!(__WordPerchExports with_types_in $crate::draft::video::listing::bindings);
            $crate::draft::video::file::bindings::export_part!(__WordPerchExports with_types_in $crate::draft::video::file::bindings);
        };

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || {
            $crate::draft::video::listing::exported::<__WordPerchExports>();
            $crate::draft::video::file::exported::<__WordPerchExports>();
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_music {
    ($part:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::music::$part::bindings::export_part!(__WordPerchExports with_types_in $crate::music::$part::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || $crate::music::$part::exported::<__WordPerchExports>();
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __contract_tests {
    ($module:ident, $contract:literal, $host:ident, $checks:path; $($case:ident,)*) => {
        mod $module {
            use super::$host as host;
            use $checks as checks;

            $(
                #[test]
                fn $case() {
                    $crate::contract::hold($contract, || checks::$case(host));
                }
            )*
        }
    };
}

#[doc(hidden)]
pub mod __private {
    pub use crate::plugin::Exports;
}
