//! The reader's no-model Intelligence (Kotlin `assistant/`, `Library.readScope`, `recapScopes`, `xray`,
//! `chapterDebrief`, `searchNotesForReader`, `runAssistantTurnForReader` and `clearAskHistory`): the rows each reads
//! and writes, statement for statement. The rules are `wordperch_domain::intelligence`'s.
//!
//! Where Kotlin would throw an exception of its own (a block outside its text, a stored reply it can't read), the
//! functions here fail with [`Error::Unhandled`] and Kotlin's message, which the routes answer as Ktor does. Only
//! notes search's FTS5 syntax (#272, slice S5i) still refuses with [`KOTLIN_ANSWERS`], and the caller leaves the
//! request to Kotlin.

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

use wordperch_accounts::Error;
use wordperch_domain::thrown::{self, Start};

/// The failure that hands a request back to Kotlin: notes search that SQLite refuses (#272, slice S5i), and a book
/// the book gate gives back to Kotlin while a run reads it.
pub const KOTLIN_ANSWERS: &str = "kotlin_answers";

/// Stored JSON Kotlin's `Json` can't decode as the serializer starting with `start`: its exception, as Ktor answers it.
pub fn unreadable(stored: &str, start: Start) -> Error {
    Error::Unhandled(thrown::unreadable_json(stored, start))
}

/// Stored JSON as Kotlin decodes it, or [`unreadable`].
pub fn decode<T: serde::de::DeserializeOwned>(stored: &str, start: Start) -> Result<T, Error> {
    serde_json::from_str(stored).map_err(|_| unreadable(stored, start))
}

/// A nullable stored column as Kotlin decodes it (`?.let { json.decodeFromString(…) }`).
pub fn decode_some<T: serde::de::DeserializeOwned>(stored: Option<&str>, start: Start) -> Result<Option<T>, Error> {
    stored.map(|s| decode(s, start)).transpose()
}
