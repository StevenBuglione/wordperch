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

pub fn unreadable(stored: &str, start: Start) -> Error {
    Error::Unhandled(thrown::unreadable_json(stored, start))
}

pub fn decode<T: serde::de::DeserializeOwned>(stored: &str, start: Start) -> Result<T, Error> {
    serde_json::from_str(stored).map_err(|_| unreadable(stored, start))
}

pub fn decode_some<T: serde::de::DeserializeOwned>(stored: Option<&str>, start: Start) -> Result<Option<T>, Error> {
    stored.map(|s| decode(s, start)).transpose()
}
