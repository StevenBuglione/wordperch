//! The SDK for WordPerch plugins (#269): a plugin is a WebAssembly component of the `wordperch-plugin` world in
//! `plugins/wit/plugin.wit`, built for `wasm32-unknown-unknown` and packed with `wordperch-plugin pack`.
//!
//! - **Write** a type that implements [`Plugin`]: [`Plugin::start`] lists what the plugin contributes, and the other
//!   methods answer the server's calls. Every one but `start` has an empty default, so a plugin writes only what it
//!   contributes. [`export!`] makes it the component's exports.
//! - **Call the host** through [`log`], [`clock`], [`settings`], [`storage`], [`reader_storage`], [`http`] and
//!   [`library`]. Each needs its permission in `plugin.json`; the server links an import the owner didn't grant to a
//!   stub that traps.
//! - **Views** are trees of [`ViewNode`], written exactly as the server writes them and checked with
//!   [`ViewNode::problems`] as the server checks them. **Endpoints** can be declared and dispatched with a [`Router`].
//! - **Test** natively with [`test_host::TestHost`]: the same calls the server makes, against fake storage, settings,
//!   books, a clock and recorded HTTP answers, with the server's permission rules.
//! - **Helpers**: [`text`] has Kotlin's text rules (UTF-16 lengths, blanks, `trim`), for plugins ported from Kotlin, and
//!   [`sha256`] a digest without dependencies.
//!
//! ```ignore
//! use wordperch_plugin::{Access, Contributions, Plugin, Request, Response, Router};
//!
//! #[derive(Default)]
//! struct Hello;
//!
//! impl Hello {
//!     fn routes() -> Router<Self> {
//!         Router::new().get("hello/{name}", Access::Reader, |_, request| {
//!             Ok(Response::json(200, &serde_json::json!({ "greeting": format!("Hello, {}", request.param("name").unwrap_or("you")) })))
//!         })
//!     }
//! }
//!
//! impl Plugin for Hello {
//!     fn start(&self) -> Result<Contributions, String> {
//!         Ok(Contributions::default().routes(&Self::routes()))
//!     }
//!
//!     fn handle(&self, request: Request) -> Result<Response, String> {
//!         Self::routes().handle(self, request)
//!     }
//! }
//!
//! wordperch_plugin::export!(Hello);
//! ```

mod contributions;
mod imports;
pub mod manifest;
mod plugin;
mod router;
pub mod sha256;
pub mod text;
mod view;

#[cfg(not(target_arch = "wasm32"))]
pub mod test_host;

/// The bindings wit-bindgen generates from `plugins/wit/plugin.wit`. Plugins use the SDK's types and functions
/// instead; these are public only for [`export!`].
#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        // `fixture` is `wordperch-plugin` plus the test-only `testing` import. A component imports only what it
        // calls, so a plugin that never calls `testing::sleep` is a `wordperch-plugin` component.
        world: "fixture",
        path: "../../wit",
        pub_export_macro: true,
        export_macro_name: "export_world",
        default_bindings_module: "wordperch_plugin::bindings",
        additional_derives: [PartialEq, Eq],
    });
}

pub use contributions::contribution_problems;
#[cfg(feature = "fixture")]
pub use imports::testing;
pub use imports::{clock, http, library, log, reader_storage, settings, storage};
pub use plugin::Plugin;
pub use router::{Handler, Router, match_path};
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

/// Makes `$plugin`, a type that implements [`Plugin`] and [`Default`], the component's exports. Use it once, in the
/// plugin's crate. Each instance the server starts (one for each reader, the owner, and the plugin itself) holds one
/// value of the type, made with `Default`.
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

        // Natively (the plugin's own tests) nothing is exported; this keeps the plugin's type from counting as unused.
        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = || <__WordPerchExports as $crate::__private::Exports>::with(|_| ());
    };
}

#[doc(hidden)]
pub mod __private {
    pub use crate::plugin::Exports;
}
