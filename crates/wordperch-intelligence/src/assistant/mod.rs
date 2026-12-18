//! The reader's no-model Intelligence (Kotlin `assistant/`, `Library.readScope`, `recapScopes`, `xray`,
//! `chapterDebrief`, `searchNotesForReader`, `runAssistantTurnForReader` and `clearAskHistory`): the rows each reads
//! and writes, statement for statement. The rules are `wordperch_domain::intelligence`'s.
//!
//! Where Kotlin would throw an exception of its own (a block outside its text, a stored reply it can't read), the
//! functions here refuse with [`KOTLIN_ANSWERS`], and the caller leaves the request to Kotlin.

pub mod answers;
mod asking;
mod history;
pub mod models;
pub mod offer;
mod scope;
mod search;
mod turns;

pub use asking::{check_scope, no_model, record_ask};
pub use history::{clear_history, forget_operations};
pub use scope::{behind, read_scope, recap};
pub use search::{NoteSearchHit, search_notes};
pub use turns::{TurnRequest, TurnResponse, run_turn};

/// The failure that hands a request back to Kotlin, which answers it with its own exception.
pub const KOTLIN_ANSWERS: &str = "kotlin_answers";
