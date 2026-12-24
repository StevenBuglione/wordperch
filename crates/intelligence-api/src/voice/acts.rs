use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use wordperch_providers_api::BoxFuture;

pub const MOST_PASSAGES: u32 = 50;
pub const MOST_WORDS: i32 = 4_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chapter {
    Numbered(u32),
    Listed(u32),
    Next,
    Previous,
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Note,
    Bookmark,
}

impl Kept {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Bookmark => "bookmark",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Pause,
    Continue,
    Back { passages: u32, bare: bool },
    Forward { passages: u32 },
    Chapter(Chapter),
    Return,
    Bookmark,
    Note(String),
    Undo(Option<Kept>),
}

impl Command {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Continue => "continue",
            Self::Back { .. } => "back",
            Self::Forward { .. } => "forward",
            Self::Chapter(_) => "chapter",
            Self::Return => "return",
            Self::Bookmark => "bookmark",
            Self::Note(_) => "note",
            Self::Undo(_) => "undo",
        }
    }

    pub fn agrees(&self, proposed: &str) -> bool {
        self.name() == proposed
            || match self {
                Self::Return => matches!(proposed, "back" | "undo"),
                Self::Chapter(_) => matches!(proposed, "back" | "forward"),
                Self::Undo(_) => proposed == "return",
                Self::Pause
                | Self::Continue
                | Self::Back { .. }
                | Self::Forward { .. }
                | Self::Bookmark
                | Self::Note(_) => false,
            }
    }

    pub const fn moves(&self) -> bool {
        matches!(
            self,
            Self::Back { .. } | Self::Forward { .. } | Self::Chapter(_) | Self::Return
        )
    }

    pub const fn steers(&self) -> bool {
        self.moves() || matches!(self, Self::Pause | Self::Continue)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub message: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Said(u64),
    Typed(Typed),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub command: Command,
    pub plays: bool,
    pub source: Source,
}

pub type Answer = Result<Value, &'static str>;

pub trait Hands: Send + Sync {
    fn book(&self) -> &str;
    fn turn(&self) -> u64;
    fn wrote(&self, message: &str);
    fn call(&self, call: Call) -> BoxFuture<'static, Answer>;
}

type Open = Arc<Mutex<HashMap<String, Arc<dyn Hands>>>>;

#[derive(Clone, Default)]
pub struct Floor(Open);

impl std::fmt::Debug for Floor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Floor({})", held(&self.0).len())
    }
}

fn held(open: &Open) -> MutexGuard<'_, HashMap<String, Arc<dyn Hands>>> {
    open.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Seat {
    open: Open,
    reader: String,
    hands: Arc<dyn Hands>,
}

impl std::fmt::Debug for Seat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Seat")
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut open = held(&self.open);
        if open
            .get(&self.reader)
            .is_some_and(|hands| Arc::ptr_eq(hands, &self.hands))
        {
            open.remove(&self.reader);
        }
    }
}

impl Floor {
    pub fn take(&self, reader: &str, hands: Arc<dyn Hands>) -> Seat {
        held(&self.0).insert(reader.to_owned(), Arc::clone(&hands));
        Seat {
            open: Arc::clone(&self.0),
            reader: reader.to_owned(),
            hands,
        }
    }

    fn at(&self, reader: &str, book: &str) -> Option<Arc<dyn Hands>> {
        held(&self.0).get(reader).filter(|hands| hands.book() == book).cloned()
    }

    pub fn reaches(&self, reader: &str, book: &str) -> bool {
        self.at(reader, book).is_some()
    }

    pub fn turn(&self, reader: &str, book: &str) -> Option<u64> {
        self.at(reader, book).map(|hands| hands.turn())
    }

    pub fn wrote(&self, reader: &str, message: &str) {
        let hands = held(&self.0).get(reader).cloned();
        if let Some(hands) = hands {
            hands.wrote(message);
        }
    }

    pub fn call(&self, reader: &str, book: &str, call: Call) -> BoxFuture<'static, Answer> {
        match self.at(reader, book) {
            Some(hands) => hands.call(call),
            None => Box::pin(std::future::ready(Err("voice_reader_not_here"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Named(&'static str, &'static str);

    impl Hands for Named {
        fn book(&self) -> &str {
            self.0
        }

        fn turn(&self) -> u64 {
            0
        }

        fn wrote(&self, _: &str) {}

        fn call(&self, _: Call) -> BoxFuture<'static, Answer> {
            Box::pin(std::future::ready(Err(self.1)))
        }
    }

    #[test]
    fn a_call_reaches_only_that_readers_newest_open_book() {
        let floor = Floor::default();
        assert!(!floor.reaches("ann", "b1"));
        let first = floor.take("ann", Arc::new(Named("b1", "first")));
        assert!(floor.reaches("ann", "b1"));
        assert!(!floor.reaches("ann", "b2"));
        assert!(!floor.reaches("bob", "b1"));
        let second = floor.take("ann", Arc::new(Named("b2", "second")));
        assert!(!floor.reaches("ann", "b1"), "the newer device has it");
        drop(first);
        assert!(floor.reaches("ann", "b2"), "the older one leaving changes nothing");
        drop(second);
        assert!(!floor.reaches("ann", "b2"));
    }
}
