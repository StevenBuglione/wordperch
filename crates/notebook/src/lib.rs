use workspace_hack as _;

mod apply;
mod archive;
mod check;
mod fence;
mod forget;
mod journal;
mod markdown;
mod model;
mod order;
mod plan;
mod read;
mod record;
mod tidy;
mod undo;
mod whole;
mod writing;

use serde_json::Value;
use wordperch_contract::types::{
    BookJournal, NotePage, NotePageChanged, NotePageHistory, NotePageUndone, NotePages, NoteScrap, NotebookHome,
};
use wordperch_notebook_api::{
    Applied, Asking, Edits, Markdown, Outcome, Packet, Ports, Restored, Search, Tidied, Tidying, Whole, Writing,
};
use wordperch_store::{Connection, Result, Sqlite};

#[derive(Debug, Clone, Copy, Default)]
pub struct Notebook;

impl wordperch_notebook_api::Notebook<Sqlite> for Notebook {
    #[inline]
    fn home<P: Ports<Sqlite>>(db: &Connection, reader: &str, now: i64) -> Result<NotebookHome> {
        journal::home::<P>(db, reader, now)
    }

    #[inline]
    fn pages<P: Ports<Sqlite>>(db: &Connection, reader: &str, search: &Search) -> Result<NotePages> {
        read::pages::<P>(db, reader, search)
    }

    #[inline]
    fn page(db: &Connection, reader: &str, page: &str) -> Result<NotePage> {
        read::page(db, reader, page)
    }

    #[inline]
    fn history(db: &Connection, reader: &str, page: &str, before: Option<i64>) -> Result<NotePageHistory> {
        record::history(db, reader, page, before)
    }

    #[inline]
    fn journal<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        before: Option<&str>,
    ) -> Result<BookJournal> {
        journal::journal::<P>(db, reader, book, before)
    }

    #[inline]
    fn markdown<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str) -> Result<Markdown> {
        markdown::one::<P>(db, reader, page)
    }

    #[inline]
    fn apply<P: Ports<Sqlite>>(db: &Connection, reader: &str, edits: &Edits, now: i64) -> Result<Outcome> {
        apply::apply::<P>(db, reader, edits, now)
    }

    #[inline]
    fn answer(db: &Connection, reader: &str, applied: &Applied) -> Result<NotePageChanged> {
        apply::answer(db, reader, applied)
    }

    #[inline]
    fn undo(db: &Connection, reader: &str, change: &str, now: i64) -> Result<NotePageUndone> {
        undo::undo(db, reader, change, now)
    }

    #[inline]
    fn readable<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str) -> Result<NotePage> {
        fence::readable::<P>(db, reader, page)
    }

    #[inline]
    fn scraps<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<NoteScrap>> {
        journal::scraps::<P>(db, reader, book)
    }

    #[inline]
    fn drafted<P: Ports<Sqlite>>(db: &Connection, reader: &str, writing: &Writing) -> Result<Edits> {
        writing::drafted::<P>(db, reader, writing)
    }

    #[inline]
    fn last_written(db: &Connection, reader: &str, page: Option<&str>, since: i64) -> Result<Option<String>> {
        record::last_written(db, reader, page, since)
    }

    #[inline]
    fn new_scraps<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, now: i64) -> Result<Vec<NoteScrap>> {
        tidy::new_scraps::<P>(db, reader, book, now)
    }

    #[inline]
    fn packet<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, now: i64) -> Result<Option<Packet>> {
        tidy::packet::<P>(db, reader, book, now)
    }

    #[inline]
    fn asking(packet: &Packet) -> Asking {
        tidy::asking(packet)
    }

    #[inline]
    fn judged(packet: &Packet, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
        tidy::judged(packet, answer)
    }

    #[inline]
    fn tidy<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        packet: &Packet,
        tidying: &Tidying,
        now: i64,
    ) -> Result<Tidied> {
        tidy::tidy::<P>(db, reader, packet, tidying, now)
    }

    #[inline]
    fn whole<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, finished: i64) -> Result<Option<Whole>> {
        whole::whole::<P>(db, reader, book, finished)
    }

    #[inline]
    fn asking_whole(whole: &Whole) -> Asking {
        whole::asking(whole)
    }

    #[inline]
    fn judged_whole(whole: &Whole, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
        whole::judged(whole, answer)
    }

    #[inline]
    fn save_whole<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        whole: &Whole,
        written: &Tidying,
        now: i64,
    ) -> Result<Tidied> {
        whole::save::<P>(db, reader, whole, written, now)
    }

    #[inline]
    fn forget_tidied<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        now: i64,
    ) -> Result<Vec<(String, i64)>> {
        forget::forget_tidied::<P>(db, reader, book, now)
    }

    #[inline]
    fn export<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: Option<&str>) -> Result<Value> {
        archive::export::<P>(db, reader, book)
    }

    #[inline]
    fn restore(db: &Connection, reader: &str, exported: &Value) -> Result<Restored> {
        archive::restore(db, reader, exported)
    }

    #[inline]
    fn exported_markdown<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: Option<&str>) -> Result<Vec<Markdown>> {
        markdown::every::<P>(db, reader, book)
    }
}
