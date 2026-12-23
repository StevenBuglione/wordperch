use workspace_hack as _;

mod change;
#[cfg(feature = "contract")]
pub mod contract;
mod ports;

pub use change::{Applied, Draft, Edits, NewPage, Operation, Outcome, PageEdit, Place, Step};
pub use ports::{Asked, NotedBook, Ports, Spot};

use serde_json::Value;
use wordperch_contract::types::{
    BookJournal, NotePage, NotePageChanged, NotePageHistory, NotePageUndone, NotePages, NoteScrap, NotebookHome,
};
use wordperch_core::db::Db;

pub const CHANGED: &str = "notebook_changed";
pub const PAGE_LINK: &str = "wordperch:page/";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub q: Option<String>,
    pub book: Option<String>,
    pub kind: Option<String>,
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markdown {
    pub title: String,
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restored {
    pub added: i32,
    pub already_here: i32,
}

pub trait Notebook<D: Db> {
    fn home<P: Ports<D>>(db: &D::Conn, reader: &str, now: i64) -> Result<NotebookHome, D::Failure>;
    fn pages<P: Ports<D>>(db: &D::Conn, reader: &str, search: &Search) -> Result<NotePages, D::Failure>;
    fn page(db: &D::Conn, reader: &str, page: &str) -> Result<NotePage, D::Failure>;
    fn history(db: &D::Conn, reader: &str, page: &str, before: Option<i64>) -> Result<NotePageHistory, D::Failure>;
    fn journal<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        before: Option<&str>,
    ) -> Result<BookJournal, D::Failure>;
    fn markdown<P: Ports<D>>(db: &D::Conn, reader: &str, page: &str) -> Result<Markdown, D::Failure>;

    fn apply<P: Ports<D>>(db: &D::Conn, reader: &str, edits: &Edits, now: i64) -> Result<Outcome, D::Failure>;
    fn answer(db: &D::Conn, reader: &str, applied: &Applied) -> Result<NotePageChanged, D::Failure>;
    fn undo(db: &D::Conn, reader: &str, change: &str, now: i64) -> Result<NotePageUndone, D::Failure>;

    fn readable<P: Ports<D>>(db: &D::Conn, reader: &str, page: &str) -> Result<NotePage, D::Failure>;
    fn scraps<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str) -> Result<Vec<NoteScrap>, D::Failure>;

    fn export<P: Ports<D>>(db: &D::Conn, reader: &str, book: Option<&str>) -> Result<Value, D::Failure>;
    fn restore(db: &D::Conn, reader: &str, exported: &Value) -> Result<Restored, D::Failure>;
    fn exported_markdown<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: Option<&str>,
    ) -> Result<Vec<Markdown>, D::Failure>;
}
