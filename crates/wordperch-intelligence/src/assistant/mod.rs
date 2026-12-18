//! The reader's no-model Intelligence (read scope, recap scopes, X-Ray, chapter debrief, notes search, assistant turns
//! and clearing Ask's history): the rows each reads and writes, statement for statement. The rules are
//! `wordperch_domain::intelligence`'s.
//!
//! Where stored state can't be used (a block outside its text, a stored reply that can't be read), the functions here
//! fail with [`Error::Unhandled`] and the message the routes answer with as a plain-text 500.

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

/// Stored JSON that can't be decoded as the type starting with `start`: the message the route's 500 holds.
pub fn unreadable(stored: &str, start: Start) -> Error {
    Error::Unhandled(thrown::unreadable_json(stored, start))
}

/// Stored JSON decoded strictly, or [`unreadable`].
pub fn decode<T: serde::de::DeserializeOwned>(stored: &str, start: Start) -> Result<T, Error> {
    serde_json::from_str(stored).map_err(|_| unreadable(stored, start))
}

/// A nullable stored column decoded as [`decode`] does, `None` when it is null.
pub fn decode_some<T: serde::de::DeserializeOwned>(stored: Option<&str>, start: Start) -> Result<Option<T>, Error> {
    stored.map(|s| decode(s, start)).transpose()
}
