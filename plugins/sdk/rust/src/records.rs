#[cfg(target_arch = "wasm32")]
use crate::folders::bindings::wordperch::plugin::records as host;
pub use crate::folders::bindings::wordperch::plugin::records::{Change, Entry, Position};
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::records as host;

pub const MOST_CHANGES: usize = 5_000;
pub const MOST_IDS: usize = 500;
pub const LONGEST_PAGE: u32 = 1_000;

pub fn put(list: &str, entry: Entry) -> Change {
    Change::Put((list.to_owned(), entry))
}

pub fn delete(list: &str, id: &str) -> Change {
    Change::Delete((list.to_owned(), id.to_owned()))
}

pub fn clear(list: &str, prefix: &str) -> Change {
    Change::Clear((list.to_owned(), prefix.to_owned()))
}

pub fn write(changes: &[Change]) -> Result<(), String> {
    host::write(changes)
}

pub fn get(list: &str, ids: &[String]) -> Vec<Entry> {
    host::get(list, ids)
}

pub fn page(list: &str, prefix: &str, after: Option<&Position>, limit: u32) -> Vec<Entry> {
    host::page(list, prefix, after, limit)
}

pub fn search(list: &str, words: &str, skip: u32, limit: u32) -> Vec<Entry> {
    host::search(list, words, skip, limit)
}

impl Entry {
    pub fn position(&self) -> Position {
        Position {
            order: self.order.clone(),
            id: self.id.clone(),
        }
    }
}
