pub mod acp;
#[cfg(not(target_arch = "wasm32"))]
pub mod bench;
#[cfg(not(target_arch = "wasm32"))]
pub mod checks;
#[cfg(not(target_arch = "wasm32"))]
pub mod contract;
mod form;
#[cfg(not(target_arch = "wasm32"))]
pub mod rehearsal;
pub mod terminal;
mod tools;
mod translator;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "harness-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_world",
        default_bindings_module: "wordperch_harness::bindings",
        additional_derives: [PartialEq, Eq],
    });
}

pub use bindings::exports::wordperch::plugin::harness::{
    AccountState, AgentWork, AnswerAudio, AnswerPiece, Conversation, EarlierMessage, Failure, FunctionCall,
    FunctionResult, HeardPiece, Image, Input, Model, Operation, OperationKind, Outcome, Output, Piece, Problem,
    ProposedAction, Speaker, Support, Task, Tools, Usage, VoiceFunction, WorkState,
};
pub use form::form;
pub use translator::{REVISION, Replies, Translator};
#[cfg(not(target_arch = "wasm32"))]
pub use wordperch_plugin::manifest::{
    self, ACTIONS, Argument, Guard, HarnessSpec, Launch, LibrarySource, MODEL_SETTING, OwnerOnly, ProgramSignIn,
    Protocol, Source, Supply, SupplyLimits, Terminal, Thinking, ToolServer, Values, VoiceName, VoiceSpec,
};

#[doc(hidden)]
pub mod __private {
    pub use crate::translator::{checked, describe, handle, open};
}

#[macro_export]
macro_rules! translator {
    ($translator:ty) => {
        #[doc(hidden)]
        struct __WordPerchHarness;

        ::std::thread_local! {
            static __SESSION: ::core::cell::RefCell<::core::option::Option<$translator>> =
                const { ::core::cell::RefCell::new(None) };
        }

        impl $crate::bindings::exports::wordperch::plugin::harness::Guest for __WordPerchHarness {
            fn describe() -> $crate::Support {
                $crate::__private::describe::<$translator>()
            }

            fn open(operation: $crate::Operation) -> ::std::vec::Vec<$crate::Output> {
                __SESSION.with_borrow_mut(|session| $crate::__private::open(session, operation))
            }

            fn handle(input: $crate::Input) -> ::std::vec::Vec<$crate::Output> {
                __SESSION.with_borrow_mut(|session| $crate::__private::handle(session, input))
            }
        }

        #[cfg(target_arch = "wasm32")]
        $crate::bindings::export_world!(__WordPerchHarness with_types_in $crate::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = $crate::__private::checked::<$translator>;
    };
}
