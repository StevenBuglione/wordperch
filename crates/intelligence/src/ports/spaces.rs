use rusqlite::Connection;
use wordperch_intelligence_api::config::Config;
use wordperch_intelligence_api::rules::book_tools::Told;
use wordperch_intelligence_api::spaces::{
    Asked, Fence, Known, Ledger, Lesson, Mark, Reading, Shelf, Space, SpacesCalls,
};
use wordperch_store::{Result, Sqlite};

use crate::spaces;
use crate::tasks::model::Message;

impl SpacesCalls<Sqlite, crate::Intelligence> for crate::Intelligence {
    #[inline]
    fn unplaced<C: Config<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        renamed: Option<&str>,
    ) -> Result<Vec<Mark>> {
        spaces::unplaced::<C>(db, reader, book, renamed)
    }
    #[inline]
    fn put_places(db: &Connection, marks: &[Mark]) -> Result<()> {
        spaces::put_places(db, marks)
    }
    #[inline]
    fn furthest<C: Config<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Mark>> {
        spaces::furthest::<C>(db, reader, book)
    }
    #[inline]
    fn fence<C: Config<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Fence>> {
        spaces::fence::<C>(db, reader, book)
    }
    #[inline]
    fn chat_books(db: &Connection, reader: &str) -> Result<Vec<String>> {
        spaces::chat_books(db, reader)
    }
    #[inline]
    fn book_of_chat(db: &Connection, reader: &str, thread: &str) -> Result<Option<String>> {
        spaces::book_of_chat(db, reader, thread)
    }
    #[inline]
    fn places<C: Config<Sqlite>>(db: &Connection, fence: &Fence, spots: &[(String, i32)]) -> Result<Vec<bool>> {
        spaces::places::<C>(db, fence, spots)
    }
    #[inline]
    fn carried<C: Config<Sqlite>>(db: &Connection, from: &Fence, edition: &str) -> Result<Option<(i32, i32)>> {
        spaces::carried::<C>(db, from, edition)
    }
    #[inline]
    fn asked(db: &Connection, reader: &str, book: &str, fence: Option<&Fence>) -> Result<Vec<Asked>> {
        spaces::asked(db, reader, book, fence)
    }
    #[inline]
    fn shelf(db: &Connection, reader: &str, space: &Space, fence: Option<&Fence>) -> Result<Shelf> {
        spaces::shelf(db, reader, space, fence)
    }
    #[inline]
    fn brief(
        db: &Connection,
        space: &Space,
        fence: Option<&Fence>,
        ledger: &mut Ledger,
        now: i64,
    ) -> Result<Option<String>> {
        spaces::brief(db, space, fence, ledger, now)
    }
    #[inline]
    fn list_chats(
        db: &Connection,
        space: &Space,
        fence: &Fence,
        ledger: &mut Ledger,
        before: Option<&str>,
    ) -> Result<Told> {
        spaces::list_chats(db, space, fence, ledger, before)
    }
    #[inline]
    fn search_chats(db: &Connection, space: &Space, fence: &Fence, ledger: &mut Ledger, query: &str) -> Result<Told> {
        spaces::search_chats(db, space, fence, ledger, query)
    }
    #[inline]
    fn read_chat(
        db: &Connection,
        space: &Space,
        fence: &Fence,
        ledger: &mut Ledger,
        reading: Reading<'_>,
    ) -> Result<Told> {
        spaces::read_chat(db, space, fence, ledger, reading)
    }
    #[inline]
    fn remember<C: Config<Sqlite>>(
        db: &Connection,
        space: &Space,
        ledger: &mut Ledger,
        lesson: Lesson<'_>,
        now: i64,
    ) -> Result<Told> {
        spaces::remember::<C>(db, space, ledger, lesson, now)
    }
    #[inline]
    fn space_of(db: &Connection, reader: &str, item: &str) -> Result<Space> {
        spaces::space_of(db, reader, item)
    }
    #[inline]
    fn correct<C: Config<Sqlite>>(db: &Connection, reader: &str, item: &str, text: &str, now: i64) -> Result<Known> {
        spaces::correct::<C>(db, reader, item, text, now)
    }
    #[inline]
    fn forget(db: &Connection, reader: &str, item: &str, now: i64) -> Result<()> {
        spaces::forget(db, reader, item, now)
    }
    #[inline]
    fn forget_asked(db: &Connection, ledger: &Ledger, key: &str, now: i64) -> Result<Told> {
        spaces::forget_asked(db, ledger, key, now)
    }

    #[inline]
    fn kept_out(db: &Connection, thread: &str) -> Result<std::collections::HashSet<String>> {
        spaces::kept_out(db, thread)
    }

    #[inline]
    fn answers_ahead(db: &Connection, thread: &str, fence: &Fence) -> Result<std::collections::HashSet<String>> {
        spaces::answers_ahead(db, thread, fence)
    }

    #[inline]
    fn private_since(db: &Connection, reader: &str) -> Result<Option<i64>> {
        spaces::private_since(db, reader)
    }

    #[inline]
    fn forget_all(db: &Connection, reader: &str, space: &Space, now: i64) -> Result<()> {
        spaces::forget_all(db, reader, space, now)
    }
    #[inline]
    fn name_sources(db: &Connection, reader: &str, fence: Option<&Fence>, messages: &mut [Message]) -> Result<()> {
        spaces::name_sources(db, reader, fence, messages)
    }
}
