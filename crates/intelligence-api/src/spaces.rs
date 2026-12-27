use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use wordperch_core::db::Db;

use crate::Hosts;
use crate::config::Config;
use crate::rules::book_tools::Told;
use crate::tasks::model::Message;
use crate::tasks::wire::{Mode, Obj, Wire};

pub const LONGEST_ITEM: usize = 200;
pub const ITEMS_PER_BOOK: usize = 100;
pub const ITEMS_PER_ANSWER: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Space {
    Book(String),
    Project(String),
}

impl Space {
    pub fn of(thread: &crate::tasks::model::Thread) -> Option<Self> {
        let project = thread.project.clone().map(Self::Project);
        project.or_else(|| thread.book.clone().map(Self::Book))
    }

    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Book(_) => "book",
            Self::Project(_) => "project",
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Book(id) | Self::Project(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Interest,
    View,
    Question,
    Settled,
}

pub const KINDS: [&str; 4] = ["interest", "view", "question", "settled"];

impl Kind {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "interest" => Self::Interest,
            "view" => Self::View,
            "question" => Self::Question,
            "settled" => Self::Settled,
            _ => return None,
        })
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Interest => "interest",
            Self::View => "view",
            Self::Question => "question",
            Self::Settled => "settled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fence {
    pub book: String,
    pub edition: String,
    pub section: i32,
    pub offset: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shut {
    pub book: String,
    pub since: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sight {
    pub fences: Vec<Fence>,
    pub shut: Vec<Shut>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Message,
    Title,
    Item,
}

impl Subject {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::Title => "title",
            Self::Item => "item",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub subject: Subject,
    pub id: String,
    pub book: String,
    pub edition: String,
    pub place: Option<(i32, i32)>,
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub thread: String,
    pub message: String,
    pub title: String,
}

impl Wire for Source {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("thread", self.thread.as_str())
            .put("message", self.message.as_str())
            .put("title", self.title.as_str())
            .done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub text: String,
    pub kind: String,
    pub by_reader: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub sources: Vec<Source>,
}

impl Wire for Known {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("text", self.text.as_str())
            .put("kind", self.kind.as_str())
            .put("byReader", self.by_reader)
            .put("createdAt", self.created_at)
            .put("updatedAt", self.updated_at)
            .list("sources", &self.sources, mode)
            .done()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    pub known: Vec<Known>,
    pub later: i64,
    pub archived_chats: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cite {
    pub thread: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLine {
    pub page: String,
    pub block: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cited {
    Chat(Cite),
    Note(NoteLine),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub cited: Cited,
    pub n: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamBook {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub project: String,
    pub books: Vec<TeamBook>,
    pub shut: Vec<Shut>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    pub team: Option<Team>,
    pub opened: Vec<TeamBook>,
    pub reader: String,
    pub thread: String,
    pub question: String,
    pub cites: Vec<Cite>,
    pub items: Vec<String>,
    pub notes: Vec<NoteLine>,
    pub drew_on: Vec<String>,
    pub kept: usize,
    pub used: Vec<Used>,
    pub pictures: Vec<Value>,
}

impl Ledger {
    pub fn opens(&mut self, book: &str) {
        let known = |books: &[TeamBook]| books.iter().find(|known| known.id == book).cloned();
        let team = self.team.as_ref().and_then(|team| known(&team.books));
        if let Some(opened) = team.filter(|_| known(&self.opened).is_none()) {
            self.draws_on(book);
            self.opened.push(opened);
        }
    }

    pub fn draws_on(&mut self, book: &str) {
        if !self.drew_on.iter().any(|known| known == book) {
            self.drew_on.push(book.to_owned());
        }
    }

    pub fn cite(&mut self, thread: &str, message: &str) -> String {
        let at = self.cites.iter().position(|c| c.message == message).unwrap_or_else(|| {
            self.cites.push(Cite {
                thread: thread.to_owned(),
                message: message.to_owned(),
            });
            self.cites.len() - 1
        });
        format!("c{}", at + 1)
    }

    pub fn cited(&self, key: &str) -> Option<&Cite> {
        numbered(key, 'c').and_then(|n| self.cites.get(n))
    }

    pub fn note(&mut self, line: NoteLine) -> String {
        self.notes.push(line);
        format!("n{}", self.notes.len())
    }

    pub fn source(&self, key: &str) -> Option<Cited> {
        let note = numbered(key, 'n').and_then(|n| self.notes.get(n)).cloned();
        note.map(Cited::Note)
            .or_else(|| self.cited(key).cloned().map(Cited::Chat))
    }

    pub fn asks(&mut self, thread: &str, question: &str) {
        if self.question != question {
            thread.clone_into(&mut self.thread);
            question.clone_into(&mut self.question);
            self.kept = 0;
            self.used.clear();
        }
    }

    pub fn item(&mut self, id: &str) -> String {
        let at = self.items.iter().position(|i| i == id).unwrap_or_else(|| {
            self.items.push(id.to_owned());
            self.items.len() - 1
        });
        format!("k{}", at + 1)
    }

    pub fn known(&self, key: &str) -> Option<&str> {
        numbered(key, 'k').and_then(|n| self.items.get(n)).map(String::as_str)
    }
}

fn numbered(key: &str, letter: char) -> Option<usize> {
    let key = key.trim().trim_start_matches('[').trim_end_matches(']');
    key.strip_prefix(letter)?.parse::<usize>().ok()?.checked_sub(1)
}

pub type SharedLedger = Arc<Mutex<Ledger>>;

pub fn open(ledger: &Mutex<Ledger>) -> MutexGuard<'_, Ledger> {
    ledger.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Default)]
pub struct Ledgers {
    turns: Mutex<HashMap<String, SharedLedger>>,
}

#[derive(Debug)]
pub struct Opened<'a> {
    ledgers: &'a Ledgers,
    turn: String,
    pub ledger: SharedLedger,
}

impl Drop for Opened<'_> {
    fn drop(&mut self) {
        self.ledgers.turns().remove(&self.turn);
    }
}

impl Ledgers {
    fn turns(&self) -> MutexGuard<'_, HashMap<String, SharedLedger>> {
        self.turns.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn open(&self, reader: &str, thread: &str, turn: &str) -> Opened<'_> {
        let ledger = Arc::new(Mutex::new(Ledger {
            reader: reader.to_owned(),
            thread: thread.to_owned(),
            question: turn.to_owned(),
            ..Ledger::default()
        }));
        self.turns().insert(turn.to_owned(), Arc::clone(&ledger));
        Opened {
            ledgers: self,
            turn: turn.to_owned(),
            ledger,
        }
    }

    pub fn of(&self, reader: &str, turn: &str) -> Option<SharedLedger> {
        let ledger = Arc::clone(self.turns().get(turn)?);
        let mine = open(&ledger).reader == reader;
        mine.then_some(ledger)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Reading<'a> {
    pub chat: &'a str,
    pub message: Option<i32>,
    pub offset: i32,
    pub before: Option<i32>,
    pub page: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub message: String,
    pub thread: String,
    pub text: String,
    pub href: Option<String>,
    pub start: Option<i64>,
    pub chapter: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Lesson<'a> {
    pub text: &'a str,
    pub kind: Kind,
    pub replaces: Option<&'a str>,
}

pub trait SpacesCalls<D: Db, I: Hosts<D>> {
    fn unplaced<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        renamed: Option<&str>,
    ) -> Result<Vec<Mark>, D::Failure>;
    fn put_places(db: &D::Conn, marks: &[Mark]) -> Result<(), D::Failure>;
    fn furthest<C: Config<D>>(db: &D::Conn, reader: &str, books: &[String]) -> Result<Vec<Mark>, D::Failure>;
    fn fence<C: Config<D>>(db: &D::Conn, reader: &str, book: &str) -> Result<Option<Fence>, D::Failure>;
    fn sight<C: Config<D>>(db: &D::Conn, reader: &str, books: &[String]) -> Result<Sight, D::Failure>;
    fn chat_books(db: &D::Conn, reader: &str) -> Result<Vec<String>, D::Failure>;
    fn books_of(db: &D::Conn, reader: &str, space: &Space) -> Result<Vec<String>, D::Failure>;
    fn books_of_chat(db: &D::Conn, reader: &str, thread: &str) -> Result<Vec<String>, D::Failure>;
    fn places<C: Config<D>>(db: &D::Conn, fence: &Fence, spots: &[(String, i32)]) -> Result<Vec<bool>, D::Failure>;
    fn carried<C: Config<D>>(db: &D::Conn, from: &Fence, edition: &str) -> Result<Option<(i32, i32)>, D::Failure>;
    fn asked(db: &D::Conn, reader: &str, book: &str, fence: Option<&Fence>) -> Result<Vec<Asked>, D::Failure>;
    fn shelf(db: &D::Conn, reader: &str, space: &Space, sight: &Sight) -> Result<Shelf, D::Failure>;
    fn brief(
        db: &D::Conn,
        space: &Space,
        sight: &Sight,
        ledger: &mut Ledger,
        now: i64,
    ) -> Result<Option<String>, D::Failure>;
    fn list_chats(
        db: &D::Conn,
        space: &Space,
        sight: &Sight,
        ledger: &mut Ledger,
        before: Option<&str>,
    ) -> Result<Told, D::Failure>;
    fn search_chats(
        db: &D::Conn,
        space: &Space,
        sight: &Sight,
        ledger: &mut Ledger,
        query: &str,
    ) -> Result<Told, D::Failure>;
    fn read_chat(
        db: &D::Conn,
        space: &Space,
        sight: &Sight,
        ledger: &mut Ledger,
        reading: Reading<'_>,
    ) -> Result<Told, D::Failure>;
    fn remember<C: Config<D>>(
        db: &D::Conn,
        space: &Space,
        ledger: &mut Ledger,
        lesson: Lesson<'_>,
        now: i64,
    ) -> Result<Told, D::Failure>;
    fn space_of(db: &D::Conn, reader: &str, item: &str) -> Result<Space, D::Failure>;
    fn correct<C: Config<D>>(db: &D::Conn, reader: &str, item: &str, text: &str, now: i64)
    -> Result<Known, D::Failure>;
    fn forget(db: &D::Conn, reader: &str, item: &str, now: i64) -> Result<(), D::Failure>;
    fn forget_asked(db: &D::Conn, ledger: &Ledger, key: &str, now: i64) -> Result<Told, D::Failure>;
    fn kept_out(db: &D::Conn, thread: &str) -> Result<HashSet<String>, D::Failure>;
    fn told_of(db: &D::Conn, thread: &str, shut: &[Shut]) -> Result<HashSet<String>, D::Failure>;
    fn answers_ahead(db: &D::Conn, thread: &str, sight: &Sight) -> Result<HashSet<String>, D::Failure>;
    fn private_since(db: &D::Conn, reader: &str) -> Result<Option<i64>, D::Failure>;
    fn forget_all(db: &D::Conn, reader: &str, space: &Space, now: i64) -> Result<(), D::Failure>;
    fn name_sources(
        db: &D::Conn,
        reader: &str,
        sight: Option<&Sight>,
        messages: &mut [Message],
    ) -> Result<(), D::Failure>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_names_only_what_the_turn_was_shown() {
        let mut ledger = Ledger::default();
        assert_eq!(ledger.cite("t1", "m1"), "c1");
        assert_eq!(ledger.cite("t1", "m2"), "c2");
        assert_eq!(ledger.cite("t1", "m1"), "c1");
        assert_eq!(ledger.cited("[c2]").map(|c| c.message.as_str()), Some("m2"));
        for key in ["c0", "c3", "k1", "2", "c-1", ""] {
            assert_eq!(ledger.cited(key), None, "{key}");
        }
        assert_eq!((ledger.item("i1").as_str(), ledger.known("k1")), ("k1", Some("i1")));
    }

    #[test]
    fn a_ledger_belongs_to_its_reader_and_ends_with_its_turn() {
        let ledgers = Ledgers::default();
        let opened = ledgers.open("ann", "t", "turn");
        assert!(ledgers.of("ann", "turn").is_some());
        assert!(ledgers.of("bob", "turn").is_none());
        drop(opened);
        assert!(ledgers.of("ann", "turn").is_none());
    }
}
